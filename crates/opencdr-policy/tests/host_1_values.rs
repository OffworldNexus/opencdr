//! HOST-1 (the bindings agree): a binding's typed values reach the same policy as the text path, in the host's one key
//! spelling, and its usage errors name the keys in that spelling. SEC-2: the caps refuse a hostile value.

use opencdr_policy::values::{MAX_LIST, MAX_NESTING, MAX_TEXT, check_list, check_text};
use opencdr_policy::{Alternatives, Policy, PolicyValue, Spelling, UsageReason, key};

type Result = core::result::Result<(), Box<dyn std::error::Error>>;

fn text(value: &str) -> PolicyValue {
    PolicyValue::Text(value.to_owned())
}

#[test]
fn host_1_a_camel_host_reads_camel_keys_and_the_snake_policy_is_the_same() -> Result {
    let camel = Policy::from_values(
        Spelling::Camel,
        &[
            ("kind", text("image")),
            ("maxDimensions", PolicyValue::Pair(2048, 2048)),
            ("outputFormat", text("png")),
        ],
    )?;
    let text_path = Policy::from_pairs([
        ("kind", "image"),
        ("max_dimensions", "2048x2048"),
        ("output_format", "png"),
    ])?;
    assert_eq!(camel, text_path);
    Ok(())
}

#[test]
fn host_1_a_snake_host_refuses_camel_keys_with_a_hint() -> Result {
    let Err(error) = Policy::from_values(
        Spelling::Snake,
        &[
            ("kind", text("image")),
            ("maxDimensions", PolicyValue::Pair(2, 2)),
        ],
    ) else {
        return Err("a camel key was accepted by a snake host".into());
    };
    assert_eq!(error.reason(), UsageReason::UnknownKey);
    assert_eq!(error.hint(), Some("max_dimensions"));
    assert!(error.valid().contains(&"max_dimensions"));
    Ok(())
}

#[test]
fn host_1_a_camel_host_refuses_snake_keys_and_lists_camel_keys() -> Result {
    let Err(error) = Policy::from_values(
        Spelling::Camel,
        &[
            ("kind", text("image")),
            ("max_dimensions", PolicyValue::Pair(2, 2)),
        ],
    ) else {
        return Err("a snake key was accepted by a camel host".into());
    };
    assert_eq!(error.hint(), Some("maxDimensions"));
    assert!(error.valid().contains(&"maxDimensions"));
    assert!(!error.valid().contains(&"max_dimensions"));
    Ok(())
}

#[test]
fn host_1_bool_and_list_values_match_their_text() -> Result {
    let typed = Policy::from_values(
        Spelling::Snake,
        &[
            ("kind", text("image")),
            (
                "input_formats",
                PolicyValue::List(vec![text("png"), text("jpeg")]),
            ),
            ("output_format", text("png")),
            ("metadata", text("keep")),
            (
                "metadata_groups",
                PolicyValue::List(vec![text("camera"), text("gps")]),
            ),
        ],
    )?;
    let spelled = Policy::from_pairs([
        ("kind", "image"),
        ("input_formats", "png,jpeg"),
        ("output_format", "png"),
        ("metadata", "keep"),
        ("metadata_groups", "camera,gps"),
    ])?;
    assert_eq!(typed, spelled);
    let lossless = Policy::from_values(
        Spelling::Snake,
        &[
            ("kind", text("image")),
            ("output_format", text("webp")),
            ("lossless", PolicyValue::Bool(true)),
        ],
    )?;
    assert!(lossless.lossless());
    Ok(())
}

#[test]
fn host_1_absent_is_skipped_and_a_null_is_refused_by_its_key() -> Result {
    let with_absent = Policy::from_values(
        Spelling::Snake,
        &[
            ("kind", text("image")),
            ("max_dimensions", PolicyValue::Absent),
            ("output_format", text("png")),
        ],
    )?;
    assert_eq!(with_absent.max_dimensions(), None);
    let Err(error) = Policy::from_values(
        Spelling::Snake,
        &[
            ("kind", text("image")),
            ("max_dimensions", PolicyValue::Null),
        ],
    ) else {
        return Err("a null box was accepted".into());
    };
    assert_eq!(error.key(), Some(key::MAX_DIMENSIONS));
    Ok(())
}

#[test]
fn host_1_name_must_be_text() -> Result {
    let Err(error) = Policy::from_values(
        Spelling::Snake,
        &[("kind", text("image")), ("name", PolicyValue::Int(5))],
    ) else {
        return Err("a numeric name was accepted".into());
    };
    assert_eq!(error.reason(), UsageReason::NameNotText);
    Ok(())
}

#[test]
fn img_15_a_quality_the_output_does_not_take_is_a_usage_error_before_any_input() -> Result {
    let Err(error) = Policy::from_values(
        Spelling::Snake,
        &[
            ("kind", text("image")),
            ("output_format", text("png")),
            ("quality", PolicyValue::Int(80)),
        ],
    ) else {
        return Err("quality with png was accepted".into());
    };
    assert_eq!(error.reason(), UsageReason::QualityWithOutput);
    Ok(())
}

#[test]
fn img_15_a_list_of_typed_alternatives_keeps_order_and_names() -> Result {
    let first = [
        ("kind", text("image")),
        ("max_dimensions", PolicyValue::Pair(2000, 2000)),
        ("name", text("photo")),
    ];
    let second = [
        ("kind", text("pages")),
        ("input_formats", PolicyValue::List(vec![text("tiff")])),
        ("name", text("scan")),
    ];
    let list = Alternatives::from_values(Spelling::Snake, &[&first, &second])?;
    let names: Vec<&str> = list.iter().map(|alternative| alternative.name()).collect();
    assert_eq!(names, ["photo", "scan"]);
    let Err(error) = Alternatives::from_values(Spelling::Snake, &[]) else {
        return Err("an empty list was accepted".into());
    };
    assert_eq!(error.reason(), UsageReason::NoAlternatives);
    Ok(())
}

#[test]
fn sec_2_the_caps_refuse_deep_long_and_large_values() -> Result {
    assert!(check_list(MAX_NESTING, MAX_LIST).is_ok());
    let Err(deep) = check_list(MAX_NESTING + 1, 1) else {
        return Err("a list nested too deep was accepted".into());
    };
    assert_eq!(deep.reason(), UsageReason::ValueTooLarge);
    assert!(check_list(1, MAX_LIST + 1).is_err());
    assert!(check_text(MAX_TEXT).is_ok());
    assert!(check_text(MAX_TEXT + 1).is_err());
    Ok(())
}
