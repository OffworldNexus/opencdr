//! The `policy.toml` form of a policy (design §1, OD-12).
//!
//! The file is parsed once, here, into the `(key, value)` text pairs that [`Policy::from_pairs`] takes, and every
//! value is then checked by the same code the CLI flags and the bindings use. This crate names no key and knows no
//! key's meaning: an unknown key, or a value outside its set, is the usage error `Policy::from_pairs` raises. Its own
//! errors are the file's shape only: a syntax error (named by line, never by text), a value of the wrong type, and
//! top-level keys mixed with `[[alternative]]` tables.
//!
//! A file has one of two shapes. Top-level keys alone are a list of one; each `[[alternative]]` table is one
//! alternative. The two cannot be mixed in one file.
//!
//! [`Policy::from_pairs`]: opencdr_policy::Policy::from_pairs

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod error;
mod file;

pub use error::FileError;
pub use file::{FromToml, MAX_FILE_BYTES, Pairs, overlay, read_pairs, read_policy_text};
