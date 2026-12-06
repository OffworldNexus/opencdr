//! WAT decoders and encoders, frame fixtures and policy builders of the host's tests. The frames come from
//! `opencdr-ir`'s own writer (never typed by hand); the decoders replay them, and the encoders echo the verified
//! stream. The identify and verifier modules used with them are the real ones.

use std::time::Duration;

use opencdr_ir::{
    AnimFrame, ColorSpace, Document, Layout, MetaEntry, MetaField, MetaValue, Page, serialise,
};
use opencdr_policy::{Channels, Format, Kind, Policy, PolicyBuilder};

/// The byte cap every test policy sets for its input, IR and output: one owner for the test budget.
pub const BUDGET_BYTES: u64 = 1 << 20;

/// The echo encoder's body: reads the whole IR stream through the verified window, writes it out unchanged.
pub const ECHO_BODY: &str = "(block $done (loop $again
    (local.set $n (call $read (local.get $off) (i64.const 4096) (i64.const 4096)))
    (br_if $done (i64.eqz (local.get $n)))
    (drop (call $write (i64.const 4096) (local.get $n)))
    (local.set $off (i64.add (local.get $off) (local.get $n)))
    (br $again)))
  (i32.const 0)";

/// Escapes every byte as a WAT string escape, so any frame can sit in a data segment.
#[must_use]
pub fn escaped(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("\\{byte:02x}")).collect()
}

/// A decoder module with `data` at offset zero and `body` as `opencdr_decode`'s body. The six arguments are
/// `input_len, max_width, max_height, max_pixels, options, meta_fields`; the body leaves an `i32` status.
#[must_use]
pub fn decoder_module(data: &[u8], body: &str) -> String {
    format!(
        r#"(module
  (import "opencdr" "read" (func $read (param i64 i64 i64) (result i64)))
  (import "opencdr" "write" (func $write (param i64 i64) (result i64)))
  (memory (export "memory") 16 64)
  (data (i32.const 0) "{}")
  (func (export "opencdr_decode") (param i64 i32 i32 i64 i64 i32) (result i32)
    {body}))"#,
        escaped(data)
    )
}

/// The write calls of `frames` in order, and the data segment that holds them.
#[must_use]
pub fn writes(frames: &[Vec<u8>]) -> (Vec<u8>, String) {
    let mut data = Vec::new();
    let mut calls = String::new();
    for frame in frames {
        calls.push_str(&format!(
            "(drop (call $write (i64.const {}) (i64.const {})))\n",
            data.len(),
            frame.len()
        ));
        data.extend_from_slice(frame);
    }
    (data, calls)
}

/// A decoder that writes `frames` one after another, then returns `status`.
#[must_use]
pub fn decoder_writing(frames: &[Vec<u8>], status: i32) -> String {
    let (data, calls) = writes(frames);
    decoder_module(&data, &format!("{calls} (i32.const {status})"))
}

/// An encoder module with `body` as `opencdr_encode`'s body, which returns the status.
#[must_use]
pub fn encoder_module(body: &str) -> String {
    format!(
        r#"(module
  (import "opencdr" "read" (func $read (param i64 i64 i64) (result i64)))
  (import "opencdr" "write" (func $write (param i64 i64) (result i64)))
  (memory (export "memory") 2 64)
  (func (export "opencdr_encode") (param i32 i64) (result i32)
    (local $off i64) (local $n i64)
    {body}))"#
    )
}

/// The echo encoder module.
#[must_use]
pub fn echo_encoder() -> String {
    encoder_module(ECHO_BODY)
}

/// A stream of a gray 8-bit page of 2 × 1 pixels, with the given metadata, as `opencdr-ir` writes it.
///
/// # Errors
///
/// A message when the document does not serialise (it always does for these fixtures).
pub fn stream(metadata: Vec<MetaEntry>) -> Result<Vec<u8>, String> {
    let document = Document {
        metadata,
        pages: vec![Page {
            width: 2,
            height: 1,
            layout: Layout::Gray8,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: vec![AnimFrame {
                delay_ms: 0,
                samples: vec![0x10, 0x20],
            }],
        }],
    };
    serialise(&document).map_err(|err| format!("the golden stream does not serialise: {err:?}"))
}

/// The frames of a stream, each whole.
///
/// # Errors
///
/// A message when the stream's framing is broken.
pub fn frames_of(bytes: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let mut frames = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let prefix = rest.get(4..8).ok_or("a frame prefix is cut")?;
        let body = usize::try_from(u32::from_le_bytes(
            prefix.try_into().map_err(|_| "a frame prefix is cut")?,
        ))
        .map_err(|_| "a frame length is out of range")?;
        let total = body.checked_add(8).ok_or("a frame length overflows")?;
        frames.push(
            rest.get(..total)
                .ok_or("a frame runs past the stream")?
                .to_vec(),
        );
        rest = rest.get(total..).ok_or("a frame runs past the stream")?;
    }
    Ok(frames)
}

/// The five frames of the golden gray stream: Begin, ImageHeader, FrameStart, Rows and End.
///
/// # Errors
///
/// As [`stream`] and [`frames_of`].
pub fn golden_frames() -> Result<Vec<Vec<u8>>, String> {
    frames_of(&stream(Vec::new())?)
}

/// The head of a PNG file: its signature and an IHDR chunk header.
#[must_use]
pub fn png_head() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    bytes.extend_from_slice(&[0, 0, 0, 13]);
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&[0; 13]);
    bytes
}

/// The head of a JPEG file: the SOI marker and a JFIF APP0 segment.
#[must_use]
pub fn jpeg_head() -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
    bytes.extend_from_slice(b"JFIF\0");
    bytes.extend_from_slice(&[0; 9]);
    bytes
}

/// The head of a HEIC file: an `ftyp` box whose major brand is `heic`.
#[must_use]
pub fn heic_head() -> Vec<u8> {
    let mut bytes = vec![0, 0, 0, 0x18];
    bytes.extend_from_slice(b"ftypheic");
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    bytes.extend_from_slice(b"mif1heic");
    bytes
}

/// The byte of the input that steers [`flagged_decoder`]: `0` decodes the stream, `1` never returns, `2` runs a
/// long bounded loop (it spends most of a small fuel budget).
pub const FLAG_AT: usize = 8;

/// A PNG head whose flag byte (see [`FLAG_AT`]) is `flag`: the document a flagged decoder reads its behaviour from.
/// It still identifies as PNG.
#[must_use]
pub fn flagged_input(flag: u8) -> Vec<u8> {
    let mut bytes = png_head();
    if let Some(byte) = bytes.get_mut(FLAG_AT) {
        *byte = flag;
    }
    bytes
}

/// A decoder that reads its input's flag byte and then behaves as the flag says, writing `frames` at the end in
/// the normal case. It is the one decoder the limit and alternative tests share, so one host can serve a refused
/// document and then the next one.
#[must_use]
pub fn flagged_decoder(frames: &[Vec<u8>]) -> String {
    let (data, calls) = writes(frames);
    let flag = format!("(i32.load8_u (i32.const {}))", 1024 + FLAG_AT);
    decoder_module(
        &data,
        &format!(
            "(local $i i32)
             (drop (call $read (i64.const 0) (i64.const 1024) (i64.const 16)))
             (if (i32.eq {flag} (i32.const 1)) (then (loop $spin (br $spin))))
             (if (i32.eq {flag} (i32.const 2)) (then
               (block $done (loop $again
                 (local.set $i (i32.add (local.get $i) (i32.const 1)))
                 (br_if $again (i32.lt_u (local.get $i) (i32.const 50000)))))))
             {calls}
             (i32.const 0)"
        ),
    )
}

/// A decoder that writes `frames` only when its options word has `bit` set, and otherwise returns `refused` (the
/// honest refusal of a shape the attempt does not permit). Bit 0 is animation, bit 3 pages.
#[must_use]
pub fn permit_decoder(frames: &[Vec<u8>], bit: u32, refused: i32) -> String {
    let (data, calls) = writes(frames);
    decoder_module(
        &data,
        &format!(
            "(if (i64.eqz (i64.and (local.get 4) (i64.const {}))) (then (return (i32.const {refused}))))
             {calls} (i32.const 0)",
            1_u64 << bit
        ),
    )
}

/// A decoder that returns `status` at once, with no frames.
#[must_use]
pub fn status_decoder(status: i32) -> String {
    decoder_module(&[], &format!("(i32.const {status})"))
}

/// A policy builder for a gray 8-bit PNG output of `kind`, with every budget set explicitly (the generated
/// defaults are #33). Call `.name(...)` and the budget methods to change it.
#[must_use]
pub fn builder(kind: Kind) -> PolicyBuilder {
    Policy::builder()
        .kind(kind)
        .channels(Channels::Gray)
        .output_format(Format::Png)
        .max_input_bytes(BUDGET_BYTES)
        .max_ir_bytes(BUDGET_BYTES)
        .max_output_bytes(BUDGET_BYTES)
        .max_memory(16 << 20)
        .max_fuel(1 << 32)
        .max_time(Duration::from_secs(20))
}

/// A metadata entry of the given field and value, for the golden stream.
///
/// # Errors
///
/// A message when the entry is not canonical.
pub fn meta(field: MetaField, value: MetaValue) -> Result<MetaEntry, String> {
    MetaEntry::new(field, value).map_err(|err| format!("the entry is not canonical: {err:?}"))
}
