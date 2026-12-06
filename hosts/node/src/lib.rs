//! The native module of the Node package `opencdr`: the `Engine` class, `disarm` (on the libuv thread pool) and
//! `disarmSync`. Nothing is created at load: the engine is built by the `Engine` constructor. Every
//! result is JSON in camelCase, with the bytes in a `Buffer`; the JavaScript layer turns those into its classes.
//!
//! `unsafe` is confined to what the napi macros expand to. The lint is `deny` rather than `forbid` because the N-API
//! registration the macros generate is `unsafe` code this crate does not write.

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod convert;
mod engine;
mod outcome;
