//! IMG-1 on the verifier's per-call fuel (ADR-0001 decision 6; #244, #245): a valid `Meta` frame whose author text is
//! 1,024 bytes of 4-byte scalars passes the real verifier module end to end, and a document of fourteen worst-case
//! metadata fields under `keep` with every group ends as a typed result while the same host serves the next file.
//! The per-call budget is `VERIFIER_CALL_FUEL` (see `verifier.rs`). The worst measured `Meta` step is the 1,024-byte
//! ASCII text, so the end-to-end tests below include it as well as the 4-byte scalars.

mod common;

use common::{
    TestResult, builder, decoder_module, decoder_writing, echo_encoder, flagged_input, frames_of,
    host, meta, png_head, stream,
};
use opencdr_ir::{MetaEntry, MetaField, MetaValue};
use opencdr_policy::{Code, Format, Kind, MetaGroup, MetadataMode};

/// Every metadata group, so every one of the fourteen fields is admitted.
const ALL_GROUPS: [MetaGroup; 6] = [
    MetaGroup::Camera,
    MetaGroup::Lens,
    MetaGroup::Author,
    MetaGroup::CaptureTime,
    MetaGroup::Exposure,
    MetaGroup::Gps,
];

/// The first `bytes / 4` scalars from U+30000 (assigned, CJK Extension G): 4 bytes each, so exactly `bytes` bytes.
fn text_of(bytes: usize) -> Vec<u8> {
    let scalars = u32::try_from(bytes / 4).unwrap_or(0);
    (0x30000_u32..0x30000_u32.saturating_add(scalars))
        .filter_map(char::from_u32)
        .collect::<String>()
        .into_bytes()
}

/// Fourteen entries in ascending id order, each at the largest text its field allows and with in-range values.
fn worst_case_entries() -> Result<Vec<MetaEntry>, String> {
    let entries = [
        meta(MetaField::CameraMake, MetaValue::Text(text_of(64)))?,
        meta(MetaField::CameraModel, MetaValue::Text(text_of(64)))?,
        meta(MetaField::LensModel, MetaValue::Text(text_of(64)))?,
        meta(MetaField::Artist, MetaValue::Text(text_of(256)))?,
        meta(MetaField::Copyright, MetaValue::Text(text_of(256)))?,
        meta(MetaField::Description, MetaValue::Text(text_of(1024)))?,
        meta(
            MetaField::CaptureTime,
            MetaValue::DateTime {
                year: 2026,
                month: 12,
                day: 31,
                hour: 23,
                minute: 59,
                second: 59,
            },
        )?,
        meta(MetaField::CaptureUtcOffset, MetaValue::UtcOffset(840))?,
        meta(
            MetaField::ExposureTime,
            MetaValue::Rational {
                numerator: u32::MAX,
                denominator: 1,
            },
        )?,
        meta(
            MetaField::FNumber,
            MetaValue::Rational {
                numerator: 14,
                denominator: 5,
            },
        )?,
        meta(MetaField::Iso, MetaValue::Count(102_400))?,
        meta(
            MetaField::FocalLength,
            MetaValue::Rational {
                numerator: 600,
                denominator: 1,
            },
        )?,
        meta(
            MetaField::GpsPosition,
            MetaValue::Gps {
                lat_e7: 900_000_000,
                lon_e7: 1_800_000_000,
            },
        )?,
        meta(MetaField::GpsAltitudeMm, MetaValue::Altitude(8_848_000))?,
    ];
    Ok(entries.into_iter().collect())
}

/// The write calls of `frames`, each at its offset in the data segment, from `base` onward.
fn write_calls(frames: &[Vec<u8>], base: usize) -> String {
    let mut at = base;
    let mut calls = String::new();
    for frame in frames {
        calls.push_str(&format!(
            "(drop (call $write (i64.const {at}) (i64.const {})))\n",
            frame.len()
        ));
        at = at.saturating_add(frame.len());
    }
    calls
}

/// A decoder that writes `first` when its input's flag byte is `1`, and `second` otherwise. The input is read at 64 KiB,
/// past the data segment, so the data cannot overlap the read.
fn two_documents(first: &[Vec<u8>], second: &[Vec<u8>]) -> String {
    let first_len: usize = first.iter().map(Vec::len).sum();
    let data = [first.concat(), second.concat()].concat();
    let body = format!(
        "(drop (call $read (i64.const 0) (i64.const 65536) (i64.const 16)))
         (if (i32.eq (i32.load8_u (i32.const 65544)) (i32.const 1))
           (then {})
           (else {}))
         (i32.const 0)",
        write_calls(first, 0),
        write_calls(second, first_len)
    );
    decoder_module(&data, &body)
}

#[test]
fn img_1_a_valid_metadata_frame_with_a_long_text_is_disarmed_end_to_end() -> TestResult {
    // 256 distinct scalars from U+30000 (assigned, CJK Extension G): 4 bytes each, 1,024 bytes in all.
    let text: String = (0x30000_u32..0x30100).filter_map(char::from_u32).collect();
    if text.len() != 1024 {
        return Err(format!("the text is {} bytes, not 1,024", text.len()));
    }
    let entry = meta(MetaField::Description, MetaValue::Text(text.into_bytes()))?;
    let frames = frames_of(&stream(vec![entry])?)?;
    let host = host(
        &[(Format::Png, decoder_writing(&frames, 0))],
        &[(Format::Png, echo_encoder())],
    )?;
    let policy = builder(Kind::Image)
        .metadata(MetadataMode::Keep)
        .metadata_groups([MetaGroup::Author])
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))?;
    host.disarm(&png_head(), &policy)
        .map(|_| ())
        .map_err(|rejected| format!("the valid frame was refused: {:?}", rejected.code()))
}

#[test]
fn img_1_a_valid_metadata_frame_of_1024_ascii_bytes_is_disarmed_end_to_end() -> TestResult {
    // 1,024 one-byte scalars: the largest text of field 6, and the worst measured step (every code point walks each
    // table lookup; `scripts/verifier-smoke.py` group vi).
    let text = "a".repeat(1024);
    let entry = meta(MetaField::Description, MetaValue::Text(text.into_bytes()))?;
    let frames = frames_of(&stream(vec![entry])?)?;
    let host = host(
        &[(Format::Png, decoder_writing(&frames, 0))],
        &[(Format::Png, echo_encoder())],
    )?;
    let policy = builder(Kind::Image)
        .metadata(MetadataMode::Keep)
        .metadata_groups([MetaGroup::Author])
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))?;
    host.disarm(&png_head(), &policy)
        .map(|_| ())
        .map_err(|rejected| format!("the valid ASCII frame was refused: {:?}", rejected.code()))
}

#[test]
fn img_1_fourteen_worst_case_metadata_frames_end_typed_and_the_host_serves_the_next_document()
-> TestResult {
    let worst = frames_of(&stream(worst_case_entries()?)?)?;
    let plain = frames_of(&stream(Vec::new())?)?;
    let host = host(
        &[(Format::Png, two_documents(&worst, &plain))],
        &[(Format::Png, echo_encoder())],
    )?;
    let policy = builder(Kind::Image)
        .metadata(MetadataMode::Keep)
        .metadata_groups(ALL_GROUPS)
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))?;

    // The worst-case document ends as a result: disarmed, or a named refusal of its own content. It is never an
    // internal error, which is what a trap or a host fault would be.
    match host.disarm(&flagged_input(1), &policy) {
        Ok(_) => {}
        Err(rejected) if rejected.code() != Code::InternalError => {}
        Err(rejected) => {
            return Err(format!(
                "the worst-case document ended as {:?}, not a typed result",
                rejected.code()
            ));
        }
    }

    // The same host then serves the next document, with no state from the first.
    host.disarm(&flagged_input(0), &policy)
        .map(|_| ())
        .map_err(|rejected| format!("the next document was refused: {:?}", rejected.code()))
}
