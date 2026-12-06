//! The text of an `unsupported-format` refusal (IMG-11, DX-2): the recognised format is named, the
//! rejection says OpenCDR does not read it yet, and the change is the remedy for that format. HEIC,
//! HEIF and AVIF senders are told the iPhone route; every other recognised format is told to send a
//! format this build decodes, listed from the format table so the list cannot drift from the decoders.

use crate::formats::FORMAT_TABLE;

/// What an `unsupported-format` refusal says when it names no format.
pub(crate) const GENERIC_WHAT: &str = "the input is a recognised format OpenCDR does not read yet";

/// The sentence of the refusal of `input_format`, which names the format.
#[must_use]
pub(crate) fn what(input_format: Option<&str>) -> String {
    match input_format {
        Some("raw") => {
            "the input is camera RAW (input_format raw), which OpenCDR recognises but does not read yet"
                .to_owned()
        }
        Some(format) => {
            format!("the input is {format}, which OpenCDR recognises but does not read yet")
        }
        None => GENERIC_WHAT.to_owned(),
    }
}

/// The change of the refusal of `input_format`. No OpenCDR setting changes either remedy.
#[must_use]
pub(crate) fn change(input_format: Option<&str>) -> String {
    match input_format {
        Some("heic" | "heif" | "avif") => "ask the sender for a JPEG or PNG copy; on an iPhone, choose \"Most Compatible\"; no OpenCDR setting changes this".to_owned(),
        _ => format!(
            "send a supported format ({}); no OpenCDR setting changes this",
            decodable_names()
        ),
    }
}

/// The names of the formats this build decodes, in table order.
fn decodable_names() -> String {
    FORMAT_TABLE
        .iter()
        .filter_map(|row| row.decoder.map(|_| row.name))
        .collect::<Vec<_>>()
        .join(", ")
}
