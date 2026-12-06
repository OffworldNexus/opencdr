//! IMG-15: usage errors come before any input. A bad key or value, a missing kind, a repeated key,
//! an empty or unsupported format list, a reserved value, or a quality or lossless choice the
//! output does not take is a usage error that names the valid choices. It echoes the developer's
//! text only when that text is short printable ASCII, and suggests the nearest key when one is close.

use core::time::Duration;

use opencdr_policy::{Format, Kind, Policy, UsageError, UsageReason, key};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn usage(pairs: &[(&str, &str)]) -> Result<UsageError, String> {
    match Policy::from_pairs(pairs.iter().copied()) {
        Err(error) => Ok(error),
        Ok(policy) => Err(format!("expected a usage error, got {policy:?}")),
    }
}

#[test]
fn img_15_an_empty_policy_has_no_kind_and_names_the_kinds() -> TestResult {
    let error = usage(&[])?;
    assert_eq!(error.reason(), UsageReason::MissingKind);
    assert_eq!(error.valid(), Kind::NAMES);
    Ok(())
}

#[test]
fn img_15_a_mistyped_key_is_echoed_and_hinted_at_its_nearest_name() -> TestResult {
    let error = usage(&[("kind", "image"), ("max_pixel", "1")])?;
    assert_eq!(error.reason(), UsageReason::UnknownKey);
    assert_eq!(error.echoed(), Some("max_pixel"));
    assert_eq!(error.hint(), Some(key::MAX_PIXELS));
    assert!(error.to_string().contains("did you mean max_pixels?"));
    assert!(error.valid().contains(&key::MAX_PIXELS));
    Ok(())
}

#[test]
fn img_15_a_key_that_is_far_from_every_name_gets_no_hint() -> TestResult {
    let error = usage(&[("kind", "image"), ("zzzzzzzz", "1")])?;
    assert_eq!(error.hint(), None);
    Ok(())
}

#[test]
fn img_15_an_unknown_value_is_echoed_and_names_the_valid_choices() -> TestResult {
    let error = usage(&[("kind", "image"), ("channels", "cmyk")])?;
    assert_eq!(error.reason(), UsageReason::UnknownValue);
    assert_eq!(error.key(), Some("channels"));
    assert_eq!(error.echoed(), Some("cmyk"));
    assert!(error.valid().contains(&"rgba"));
    Ok(())
}

#[test]
fn img_15_a_repeated_key_is_a_usage_error() -> TestResult {
    let error = usage(&[("kind", "image"), ("kind", "pages")])?;
    assert_eq!(error.reason(), UsageReason::DuplicateKey);
    assert_eq!(error.key(), Some("kind"));
    Ok(())
}

#[test]
fn img_15_empty_or_unsupported_input_formats_are_usage_errors() -> TestResult {
    let empty = usage(&[("kind", "image"), ("input_formats", "  ")])?;
    assert_eq!(empty.reason(), UsageReason::EmptyInputFormats);
    assert_eq!(empty.valid(), Format::NAMES);
    let heic = usage(&[("kind", "image"), ("input_formats", "png,heic")])?;
    assert_eq!(heic.reason(), UsageReason::UnsupportedInputFormat);
    assert_eq!(heic.key(), Some("input_formats"));
    let unknown = usage(&[("kind", "image"), ("input_formats", "bmpx")])?;
    assert_eq!(unknown.reason(), UsageReason::UnknownValue);
    Ok(())
}

#[test]
fn img_15_a_reserved_colour_space_is_a_usage_error_but_a_misspelt_tone_mapping_is_not_reserved()
-> TestResult {
    let colour = usage(&[("kind", "image"), ("color_space", "rec2020")])?;
    assert_eq!(colour.reason(), UsageReason::ReservedValue);
    assert_eq!(colour.valid(), &["srgb", "display-p3"]);
    let tone = usage(&[("kind", "image"), ("tone_mapping", "nnone")])?;
    assert_eq!(tone.reason(), UsageReason::UnknownValue);
    assert_eq!(tone.valid(), &["none"]);
    assert_eq!(tone.echoed(), Some("nnone"));
    Ok(())
}

#[test]
fn img_15_tone_mapping_none_is_the_only_value_and_builds() -> TestResult {
    let policy = Policy::from_pairs([("kind", "image"), ("tone_mapping", "none")])?;
    assert_eq!(policy.tone_mapping(), opencdr_policy::ToneMapping::None);
    let built = Policy::builder()
        .kind(Kind::Image)
        .tone_mapping(opencdr_policy::ToneMapping::None)
        .build()?;
    assert_eq!(built, policy);
    Ok(())
}

#[test]
fn img_15_quality_outside_one_to_one_hundred_is_a_usage_error() -> TestResult {
    for value in ["0", "101", "many"] {
        let error = usage(&[("kind", "image"), ("quality", value)])?;
        assert_eq!(error.reason(), UsageReason::UnknownValue);
        assert_eq!(error.key(), Some("quality"));
        assert_eq!(error.valid(), &["1 to 100"]);
    }
    Ok(())
}

#[test]
fn img_15_the_builder_refuses_an_empty_box_side_with_the_key_named() -> TestResult {
    let error = Policy::builder()
        .kind(Kind::Image)
        .max_dimensions(0, 10)
        .build()
        .err()
        .ok_or("a zero side must be refused")?;
    assert_eq!(error.reason(), UsageReason::UnknownValue);
    assert_eq!(error.key(), Some(key::MAX_DIMENSIONS));
    Ok(())
}

#[test]
fn img_15_a_name_outside_its_rule_is_refused_without_echoing_it() -> TestResult {
    let error = Policy::builder()
        .kind(Kind::Image)
        .name("bad name!")
        .build()
        .err()
        .ok_or("a name with a space and a bang must be refused")?;
    assert_eq!(error.reason(), UsageReason::InvalidName);
    assert_eq!(error.key(), Some(key::NAME));
    assert!(!error.to_string().contains("bad name"));
    Ok(())
}

#[test]
fn img_15_budgets_parse_with_their_units() -> TestResult {
    let policy = Policy::from_pairs([
        ("kind", "image"),
        ("max_input_bytes", "4MiB"),
        ("max_time", "10s"),
        ("max_fuel", "1000"),
    ])?;
    assert_eq!(policy.limits().max_input_bytes, Some(4_194_304));
    assert_eq!(policy.limits().max_time, Some(Duration::from_secs(10)));
    assert_eq!(policy.limits().max_fuel, Some(1_000));
    Ok(())
}
