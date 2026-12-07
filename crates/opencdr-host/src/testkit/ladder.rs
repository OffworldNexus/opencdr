//! The PNG size ladder (ADR-0003 decisions 1, 3 and 10; issue #33): real PNG files, from 8 × 8 to 65,535 × 16, each
//! disarmed through the real identify, decoder, verifier and encoder, with every VM's peak linear memory and fuel read
//! back from that run. The figures are deterministic: the pictures come from seeded generators and no clock is read.
//! The example `measure_png` prints the whole ladder; the resource tests read a subset of it by row name.
//!
//! `case` is one row and its modifiers, `rows` is the ladder's list, `cross` the layout cross, `measure` disarms one row.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "the ladder builds its own pictures from its own sizes"
)]

mod case;
mod content;
mod cross;
mod layout;
mod measure;
mod rows;

pub use case::{
    Case, DECODE_REFERENCE, ENCODE_REFERENCE, Writer, channels_name, reference_writer, writer_of,
};
pub use content::{Content, Filter};
pub use layout::InputLayout;
pub use measure::{Measurement, measure, png_host};
pub use rows::png_ladder;
