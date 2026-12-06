//! OpenCDR pixel arithmetic, shared by every decoder (ADR-0002 decision 3, design §4.5).
//!
//! Everything here is integer-only, checked, and works on encoded sample values: depth conversion
//! ([`depth`]), the luma of a colour row ([`channels`]), compositing onto a background
//! ([`composite`]), and the streaming area-average resampler that decodes at the target size
//! ([`resample`]). No function reads an input byte or touches a host call, so each is exact on
//! every host and testable on its own.
//!
//! The crate is `no_std` with `alloc`: the resampler's buffers are reserved fallibly, so an
//! allocation failure is a typed error, never an abort.

#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

extern crate alloc;

pub mod channels;
pub mod composite;
pub mod depth;
pub mod resample;
