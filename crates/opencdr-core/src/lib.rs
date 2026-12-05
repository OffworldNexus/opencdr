//! OpenCDR core: the `no_std` vocabulary that the policy and the guests share (ADR-0001, #175).
//!
//! It owns the things that must exist exactly once: the identify guest's format ids ([`FormatId`]),
//! the fit arithmetic of a page ([`fit_page`], [`pixel_count`]), the EXIF orientation transforms
//! ([`Orientation`]), the decoder and encoder status sets ([`status`]), and the positional read loop
//! over the `read` import ([`read_at`]) with the address conversion it needs ([`guest_address`]).
//! It has no dependency and no I/O, so a guest can link it without reaching the policy. A refusal
//! here is a small typed error; `opencdr-policy` and the guest SDK turn it into their own.

#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod fit;
mod format_id;
mod orientation;
mod read;
pub mod status;

pub use fit::{FitError, Fitted, OversizeMode, PageCaps, fit_page, pixel_count};
pub use format_id::FormatId;
pub use orientation::Orientation;
pub use read::{ReadError, guest_address, read_at};
