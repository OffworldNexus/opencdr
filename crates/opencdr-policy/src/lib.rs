//! OpenCDR policy: what a caller accepts and what it can afford, decided before any byte is decoded.
//!
//! This crate owns the vocabulary every surface shares: the key spellings ([`key`]), the closed
//! [`Kind`] and [`Format`] sets, the [`Policy`] and its builder, the ordered [`Alternatives`] (one
//! to eight), the input format table and its identification refusals, the output capability table,
//! the status-to-code table of the decoder and encoder, the typed [`Rejected`] result, the fit and
//! orientation arithmetic, and the plain-data resource model in [`resource`].
//!
//! Values are passed in; nothing here reads the environment, does I/O or sees input bytes. Typed
//! hosts build a [`Policy`] with [`Policy::builder`]. Text surfaces (the CLI, `policy.toml`, a
//! binding's pairs) use [`Policy::from_pairs`], which parses the text once and ends in the same
//! checks.
//!
//! The verifier parameters and the decoder and encoder options of an attempt come only from
//! [`Policy::attempt_params`] (or [`Alternative::attempt_params`]), which returns an [`AttemptParams`]
//! with private fields. The host core takes that type and nothing else, so no caller can pair a kind
//! with flags the policy did not derive. The IR's constructors are wire and fixture builders.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[macro_use]
mod spelling;

pub mod key;
pub mod resource;

mod alternatives;
mod attempt;
mod code;
mod colour_report;
mod fit;
mod formats;
mod kind;
mod limit;
mod limits;
mod meta_group;
mod output;
mod pairs;
mod policy;
mod rejected;
mod status;
mod unsupported;
mod usage;
mod value;
pub mod values;

pub use alternatives::{Alternative, Alternatives, MAX_ALTERNATIVES, Matched};
pub use attempt::AttemptParams;
pub use code::Code;
pub use colour_report::{ColourReport, ReportName, ReportRule};
pub use fit::{Fitted, PageCaps, fit_page, pixel_count};
pub use formats::{FORMAT_TABLE, Format, FormatRow, identify_refusal, row_for_id};
pub use key::Spelling;
pub use kind::Kind;
pub use limit::LimitValue;
pub use limits::{
    INTERIM_DEFAULT_MAX_FUEL, INTERIM_DEFAULT_MAX_INPUT_BYTES, INTERIM_DEFAULT_MAX_IR_BYTES,
    INTERIM_DEFAULT_MAX_MEMORY, INTERIM_DEFAULT_MAX_OUTPUT_BYTES, INTERIM_DEFAULT_MAX_TIME, Limits,
    input_bytes_refusal,
};
pub use meta_group::{MetaGroup, MetaGroups};
pub use opencdr_core::Orientation;
pub use opencdr_core::report::{Gamut, Mapping, SourceColour};
pub use opencdr_ir::{MetaFields, MetaMode};
pub use output::output_refusal;
pub use policy::{DEFAULT_QUALITY, Policy, PolicyBuilder};
pub use rejected::{Reason, Rejected};
pub use status::{
    DecodeOutcome, EarlierFact, Permits, Source, decoder_outcome, encoder_outcome, fact_of,
    skip_refusal,
};
pub use usage::{UsageError, UsageReason, nearest_in, nearest_key};
pub use value::dimensions as parse_dimensions;
pub use value::{
    Background, BitDepth, Channels, ColourName, MAX_SIDE, MetadataMode, Oversize, ToneMapping,
    colour_name, colour_space,
};
pub use values::PolicyValue;
