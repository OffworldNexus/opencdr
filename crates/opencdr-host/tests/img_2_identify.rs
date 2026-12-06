//! IMG-2, IMG-6 and IMG-11 on the real identify module: a PNG and a JPEG are named, unknown and empty
//! input is `unknown-format`, and HEIC is recognised and refused by name through the policy's
//! identification mapping (ADR-0001 decision 7; design §4.3).

mod common;

use common::{TestResult, standard_host};
use opencdr_core::FormatId;
use opencdr_host::IdentifyOutcome;
use opencdr_policy::{Code, Kind, Policy, identify_refusal, row_for_id};

/// The first bytes of a PNG: the signature and an IHDR chunk header.
fn png_head() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    bytes.extend_from_slice(&[0, 0, 0, 13]);
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&[0; 13]);
    bytes
}

/// The first bytes of a JFIF JPEG: the SOI marker and an APP0 segment.
fn jpeg_head() -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
    bytes.extend_from_slice(b"JFIF\0");
    bytes.extend_from_slice(&[0; 9]);
    bytes
}

/// The first bytes of a HEIC file: an `ftyp` box whose major brand is `heic`.
fn heic_head() -> Vec<u8> {
    let mut bytes = vec![0, 0, 0, 0x18];
    bytes.extend_from_slice(b"ftypheic");
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    bytes.extend_from_slice(b"mif1heic");
    bytes
}

fn identified(outcome: &IdentifyOutcome) -> Option<FormatId> {
    match outcome {
        IdentifyOutcome::Identified(id) => Some(*id),
        IdentifyOutcome::Refused(_) => None,
    }
}

fn refused_code(outcome: &IdentifyOutcome) -> Option<Code> {
    match outcome {
        IdentifyOutcome::Identified(_) => None,
        IdentifyOutcome::Refused(rejected) => Some(rejected.code()),
    }
}

#[test]
fn img_2_png_and_jpeg_magic_are_named() -> TestResult {
    let host = standard_host()?;
    let png = host.identify(&png_head());
    if identified(&png) != Some(FormatId::Png) {
        return Err(format!("a PNG was not named as PNG: {png:?}"));
    }
    let jpeg = host.identify(&jpeg_head());
    if identified(&jpeg) != Some(FormatId::Jpeg) {
        return Err(format!("a JPEG was not named as JPEG: {jpeg:?}"));
    }
    Ok(())
}

#[test]
fn img_6_unknown_and_empty_input_is_unknown_format() -> TestResult {
    let host = standard_host()?;
    let unknown = host.identify(b"this is not any format OpenCDR knows about");
    if refused_code(&unknown) != Some(Code::UnknownFormat) {
        return Err(format!(
            "unknown bytes were not unknown-format: {unknown:?}"
        ));
    }
    let empty = host.identify(&[]);
    if refused_code(&empty) != Some(Code::UnknownFormat) {
        return Err(format!("empty input was not unknown-format: {empty:?}"));
    }
    Ok(())
}

#[test]
fn img_11_heic_is_named_and_refused_by_name() -> TestResult {
    let host = standard_host()?;
    let outcome = host.identify(&heic_head());
    let Some(id) = identified(&outcome) else {
        return Err(format!("HEIC was not recognised: {outcome:?}"));
    };
    if id != FormatId::Heic {
        return Err(format!("HEIC was named as another format: {id:?}"));
    }
    let row = row_for_id(u64::from(id.code())).ok_or("the HEIC id has no format row")?;
    if row.name != "heic" || row.decoder.is_some() {
        return Err("the HEIC row is not a decoder-less heic row".to_owned());
    }
    let policy: Policy = Policy::builder()
        .kind(Kind::Image)
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))?;
    let refusal = identify_refusal(&policy, u64::from(id.code()))
        .ok_or("a recognised HEIC was not refused")?;
    if refusal.code() != Code::UnsupportedFormat || refusal.input_format() != Some("heic") {
        return Err(format!(
            "HEIC was not refused as unsupported-format naming heic: {:?}",
            refusal.code()
        ));
    }
    Ok(())
}
