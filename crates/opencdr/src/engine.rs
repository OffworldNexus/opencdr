//! The engine: one host of the embedded modules, built once and reused for every document.
//!
//! [`Engine::new`] is the only place the embedded modules become a [`Host`]: it pins each module to its build-time
//! digest, names the PNG encoder and decoder by the constants of `opencdr-guest-png` and the WebP encoder by those of
//! `opencdr-guest-webp`, and gives the host the one import budget. Nothing is read from the environment, and nothing is
//! global.

use opencdr_guest_png::{DECODER_PIN, ENCODER_PIN};
use opencdr_host::{
    ABI_VERSION, AsAlternatives, Disarmed, EncoderInfo, Host, HostConfig, HostError, ImportFuel,
    ModulePin, ModulePins, ModuleSource, Role,
};
use opencdr_policy::{Alternatives, Code, Format, Rejected, UsageError};

use crate::modules::{
    IDENTIFY, IDENTIFY_SHA256, PNG_DECODE, PNG_DECODE_SHA256, PNG_ENCODE, PNG_ENCODE_SHA256,
    VERIFIER, VERIFIER_SHA256, WEBP_ENCODE, WEBP_ENCODE_SHA256,
};

/// The fuel each checked import debits from the calling guest: 1,000 per call and one per byte moved.
const IMPORT_FUEL: ImportFuel = ImportFuel {
    per_call: 1_000,
    per_byte: 1,
};

/// The version the identify and verifier modules are pinned under: this crate's own.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A host of the embedded modules. Build one per process and reuse it: building it compiles the modules.
pub struct Engine {
    host: Host,
}

impl Engine {
    /// Compiles and checks the embedded modules and starts the host.
    ///
    /// # Errors
    ///
    /// A [`HostError`] when the runtime cannot start or a module fails its pin or its load check. No error carries
    /// module bytes or runtime text.
    pub fn new() -> Result<Self, HostError> {
        Ok(Self {
            host: Host::new(config())?,
        })
    }

    /// Disarms `input` under `alternatives`: a [`Policy`](opencdr_policy::Policy), an
    /// [`Alternatives`](opencdr_policy::Alternatives) list, or a slice or array of policies. The first alternative
    /// that ends `Disarmed` wins. An alternative that names no budget runs under the interim defaults of the policy.
    ///
    /// # Errors
    ///
    /// The rejection of the alternative (a list of one), or `no-alternative-accepted` with one reason per
    /// alternative. A slice that is not a valid list is `usage` (exit 2). Input bytes never appear in a rejection.
    pub fn disarm(
        &self,
        input: &[u8],
        alternatives: impl AsAlternatives,
    ) -> Result<Disarmed, Box<Rejected>> {
        let list = alternatives
            .as_alternatives()
            .map_err(|error| Box::new(Rejected::usage(&error)))?;
        let completed = complete(&list).map_err(|_| internal())?;
        self.host.disarm(input, &completed)
    }
}

/// Disarms `input` under `alternatives`, starting an [`Engine`] for this call. Costs one module compilation: a caller
/// that disarms more than once keeps an [`Engine`].
///
/// The rejection is boxed, as the host returns it. Its methods (`code()`, `key()`, `limit()`, `render()`) are reached
/// through the box as usual.
///
/// # Errors
///
/// As [`Engine::disarm`]; a host that cannot start is `internal-error`.
pub fn disarm(input: &[u8], alternatives: impl AsAlternatives) -> Result<Disarmed, Box<Rejected>> {
    let engine = Engine::new().map_err(|_| internal())?;
    engine.disarm(input, alternatives)
}

/// Every policy of the list with its unset budgets filled by the interim defaults. Names and order are kept, so the
/// rebuilt list is the same list with budgets.
fn complete(list: &Alternatives) -> Result<Alternatives, UsageError> {
    let policies = list
        .iter()
        .map(|alternative| alternative.policy().with_default_limits())
        .collect();
    Alternatives::new(policies)
}

/// The rejection of a fault inside OpenCDR: the host could not start, or the list could not be completed.
fn internal() -> Box<Rejected> {
    Box::new(Rejected::new(Code::InternalError))
}

/// The host configuration of the embedded modules: the five modules, their pins and the import budget.
fn config() -> HostConfig {
    HostConfig {
        modules: vec![
            ModuleSource::Identify(IDENTIFY.to_vec()),
            ModuleSource::Verifier(VERIFIER.to_vec()),
            ModuleSource::Decoder(Format::Png, PNG_DECODE.to_vec()),
            ModuleSource::Encoder(Format::Png, PNG_ENCODE.to_vec()),
            ModuleSource::Encoder(Format::Webp, WEBP_ENCODE.to_vec()),
        ],
        pins: ModulePins::new(vec![
            pin(
                Role::Identify,
                None,
                IDENTIFY_SHA256,
                ("opencdr-identify", VERSION),
            ),
            pin(
                Role::Verifier,
                None,
                VERIFIER_SHA256,
                ("opencdr-verifier", VERSION),
            ),
            pin(
                Role::Decoder,
                Some(Format::Png),
                PNG_DECODE_SHA256,
                DECODER_PIN,
            ),
            pin(
                Role::Encoder,
                Some(Format::Png),
                PNG_ENCODE_SHA256,
                ENCODER_PIN,
            ),
            pin(
                Role::Encoder,
                Some(Format::Webp),
                WEBP_ENCODE_SHA256,
                opencdr_guest_webp::ENCODER_PIN,
            ),
        ]),
        import_fuel: IMPORT_FUEL,
    }
}

/// One module's pin: its role and format, its digest, the ABI this host implements and its identity.
fn pin(
    role: Role,
    format: Option<Format>,
    sha256: [u8; 32],
    (name, version): (&str, &str),
) -> ModulePin {
    ModulePin {
        role,
        format,
        sha256,
        abi: ABI_VERSION,
        identity: EncoderInfo {
            name: name.to_owned(),
            version: version.to_owned(),
        },
    }
}
