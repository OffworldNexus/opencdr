//! The `opencdr` command, as a library so its rules run in tests over injected streams. `main` is the composition root:
//! it reads the environment and the terminals once and calls [`run`]. Nothing else in this crate reads either.
//!
//! The command never writes an image to a terminal, colours a pipe only when `--color always` asks, reads no input before its usage is checked,
//! and prints every rejection as the policy renders it, which names no input byte. Every write goes through the sink
//! (`render::Sink`), the one place the lints of the crate's `clippy.toml` allow a write method.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::disallowed_methods, clippy::disallowed_macros)]

mod args;
mod budget;
mod cli;
mod disarm;
mod dispatch;
mod exit;
mod explain;
mod help;
mod input;
mod output;
mod policies;
mod render;
mod report;
mod streams;

pub use dispatch::{VERSION, run};
pub use streams::{Env, Streams, Terminal};
