//! OpenCDR identify guest (ADR-0001 decision 7, design §4.3): names the format of an input from its
//! first 256 bytes, so a refusal happens before any decoder exists.
//!
//! The rule is [`identify`]: three precedence groups, the first match wins. It is pure, allocates
//! nothing and reads at most [`PREFIX_LEN`] bytes. The wasm module (`cfg(target_arch = "wasm32")`)
//! adds the `opencdr_identify` export and its one import, `read`, in the `entry` module, the only
//! place where `unsafe` is allowed.
//!
//! The crate is `no_std` on `wasm32`, the target that ships. Native builds (tests, the workspace
//! lint run) link `std`, because a native `cdylib` of a `no_std` crate needs a panic handler that
//! would clash with `std` in every test binary that links this crate.

#![cfg_attr(target_arch = "wasm32", no_std)]
#![deny(unsafe_code)]
#![warn(missing_docs)]

mod bytes;
mod isobmff;
mod magic;
mod rule;
mod svg;

#[cfg(target_arch = "wasm32")]
mod entry;

pub use opencdr_core::FormatId;
pub use rule::{PREFIX_LEN, identify};
