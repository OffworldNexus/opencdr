//! The policy's constructors that the host uses instead of hand-building reasons (ADR-0001 decisions 8 and 11):
//! `Source::of`, `Rejected::unsupported_format`, `Rejected::output_not_available` and `Rejected::exceeded`. One
//! test each, named for the story whose rejection it builds.

use opencdr_core::FormatId;
use opencdr_policy::{Code, Format, LimitValue, Rejected, Source, key, row_for_id};

#[test]
fn img_2_the_decoder_source_is_tiff_only_for_tiff() {
    assert_eq!(Source::of(Format::Tiff), Source::Tiff);
    assert_eq!(Source::of(Format::Png), Source::Other);
}

#[test]
fn img_11_unsupported_format_names_the_recognised_row() {
    let Some(row) = row_for_id(u64::from(FormatId::Heic.code())) else {
        unreachable!("the HEIC row is in the table");
    };
    let rejected = Rejected::unsupported_format(row);
    assert_eq!(rejected.code(), Code::UnsupportedFormat);
    assert_eq!(rejected.input_format(), Some("heic"));
}

#[test]
fn img_9_output_not_available_is_keyed_by_output_format() {
    let rejected = Rejected::output_not_available(Format::Tiff);
    assert_eq!(rejected.code(), Code::OutputNotAvailable);
    assert_eq!(rejected.key(), Some(key::OUTPUT_FORMAT));
}

#[test]
fn res_3_exceeded_names_its_code_key_and_limit() {
    let rejected = Rejected::exceeded(Code::FuelExceeded, key::MAX_FUEL, LimitValue::Fuel(7));
    assert_eq!(rejected.code(), Code::FuelExceeded);
    assert_eq!(rejected.key(), Some(key::MAX_FUEL));
    assert_eq!(rejected.limit(), Some(LimitValue::Fuel(7)));
}
