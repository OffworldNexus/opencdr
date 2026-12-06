//! OpenCDR for Rust: disarm a file into a fresh one that fits a policy.
//!
//! The input is decoded in a sandboxed VM, the intermediate representation it emits is checked by a verifier, and
//! a brand-new file is encoded from that verified representation alone. The output depends only on the verified
//! representation and the policy, so a hostile input can at worst change which allowed outcome you get, never what
//! the output contains. OpenCDR does not detect malicious documents.
//!
//! The quickstart in Rust. The output is PNG here: lossy WebP, the default for an image, is offered only once its
//! encoder passes its trust gate, so this build names `output_format(Format::Png)` explicitly.
//!
//! ```
//! use opencdr::{disarm, Format, Kind, Policy};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let upload = opencdr_testkit::pngs::build((8, 8), (0, 8), false, &[7; 64], &[]);
//! let policy = Policy::builder()
//!     .kind(Kind::Image)
//!     .max_dimensions(2048, 2048)
//!     .output_format(Format::Png)
//!     .build()?;
//! let clean = disarm(&upload, &policy)?;
//! assert_eq!(clean.matched.position(), 1);
//! # Ok(())
//! # }
//! ```
//!
//! A list of policies is tried in order, most specific first, and the first one that disarms wins. A slice works
//! directly, and the matched alternative is named by its position and its name:
//!
//! ```
//! use opencdr::{disarm, Format, Kind, Policy};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let upload = opencdr_testkit::pngs::build((8, 8), (0, 8), false, &[7; 64], &[]);
//! let tiny = Policy::builder().name("tiny").kind(Kind::Image).max_dimensions(4, 4)
//!     .oversize(opencdr::Oversize::Reject).output_format(Format::Png).build()?;
//! let wide = Policy::builder().name("wide").kind(Kind::Image).output_format(Format::Png).build()?;
//! let clean = disarm(&upload, &[tiny, wide])?;
//! assert_eq!((clean.matched.position(), clean.matched.name()), (2, "wide"));
//! # Ok(())
//! # }
//! ```
//!
//! An [`Engine`] keeps one compiled host for many documents; [`disarm`] starts one per call. The crate reads no
//! environment and holds no global state. It embeds the four PNG-path modules that `make modules` copies into
//! `dist/modules`, so a build needs that step first.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod engine;
mod modules;
mod notes;
mod outcome;

pub use engine::{Engine, disarm};
pub use notes::{Note, notes};
pub use opencdr_host::{AsAlternatives, Disarmed, HostError, PageInfo};
pub use opencdr_ir::ColorSpace;
pub use opencdr_policy::values::{check_list, check_text, too_large};
pub use opencdr_policy::{
    Alternative, Alternatives, Background, BitDepth, Channels, Code, Format, Gamut,
    INTERIM_DEFAULT_MAX_FUEL, INTERIM_DEFAULT_MAX_INPUT_BYTES, INTERIM_DEFAULT_MAX_IR_BYTES,
    INTERIM_DEFAULT_MAX_MEMORY, INTERIM_DEFAULT_MAX_OUTPUT_BYTES, INTERIM_DEFAULT_MAX_TIME, Kind,
    LimitValue, Limits, MAX_ALTERNATIVES, Mapping, Matched, MetaGroup, MetadataMode, Orientation,
    Oversize, Policy, PolicyBuilder, PolicyValue, Reason, Rejected, ReportName, SourceColour,
    Spelling, ToneMapping, UsageError, UsageReason, colour_name, key, nearest_key,
    parse_dimensions, resource,
};
pub use outcome::{
    DisarmedRecord, Outcome, PageRecord, ReasonRecord, RejectedRecord, UsageRecord, guarded,
    refuse_before_copy,
};
