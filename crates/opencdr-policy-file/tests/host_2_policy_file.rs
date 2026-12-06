//! HOST-2 and DX-2 through the policy file: a `policy.toml` means the same policy as the same keys given as text, and
//! a file that is wrong is refused with a usage error that names the key and never the file's text.

use opencdr_policy::{Alternatives, Kind, Policy, UsageReason};
use opencdr_policy_file::{FileError, FromToml, read_pairs};

type TestResult = Result<(), String>;

#[test]
fn host_2_a_policy_file_is_the_same_policy_as_the_same_keys_given_as_text() -> TestResult {
    let file = "kind = \"image\"\nmax_dimensions = \"2000x2000\"\nmetadata = \"keep\"\nmetadata_groups = [\"camera\", \"gps\"]\nlossless = true\noutput_format = \"webp\"\n";
    let from_file = Policy::from_toml(file).map_err(|e| e.to_string())?;
    let from_text = Policy::from_pairs([
        ("kind", "image"),
        ("max_dimensions", "2000x2000"),
        ("metadata", "keep"),
        ("metadata_groups", "camera,gps"),
        ("lossless", "true"),
        ("output_format", "webp"),
    ])
    .map_err(|e| e.to_string())?;
    if from_file != from_text {
        return Err("the file and the text pairs are different policies".to_owned());
    }
    Ok(())
}

#[test]
fn host_2_top_level_keys_are_a_list_of_one_and_tables_are_each_an_alternative() -> TestResult {
    let single = read_pairs("kind = \"image\"\n").map_err(|e| e.to_string())?;
    if single.len() != 1 {
        return Err(format!("top-level keys gave {} alternatives", single.len()));
    }
    let list = Alternatives::from_toml(
        "[[alternative]]\nname = \"photo\"\nkind = \"image\"\nmax_dimensions = \"2000x2000\"\n\n[[alternative]]\nkind = \"pages\"\ninput_formats = [\"tiff\"]\n",
    )
    .map_err(|e| e.to_string())?;
    let names: Vec<(u8, String)> = list
        .iter()
        .map(|alternative| (alternative.position(), alternative.name().to_owned()))
        .collect();
    if names != [(1, "photo".to_owned()), (2, "2".to_owned())] {
        return Err(format!("the names are {names:?}"));
    }
    if list.as_slice().first().map(|a| a.policy().kind()) != Some(Kind::Image) {
        return Err("the first alternative is not kind = image".to_owned());
    }
    Ok(())
}

#[test]
fn dx_2_a_mixed_file_is_refused_with_its_shape_and_no_file_text() -> TestResult {
    let mixed = "kind = \"image\"\n[[alternative]]\nkind = \"pages\"\n";
    match read_pairs(mixed) {
        Err(FileError::MixedForms) => {}
        other => return Err(format!("expected MixedForms, got {other:?}")),
    }
    let text = FileError::MixedForms.to_string();
    if !text.starts_with("error[usage]:") || text.contains("pages") {
        return Err(format!("the mixed-forms error is {text}"));
    }
    Ok(())
}

#[test]
fn dx_2_an_unknown_key_is_the_policy_usage_error_naming_the_valid_keys() -> TestResult {
    let error = match Policy::from_toml("kind = \"image\"\nmax_dimention = \"2000x2000\"\n") {
        Err(FileError::Usage(usage)) => usage,
        other => return Err(format!("expected a usage error, got {other:?}")),
    };
    if error.reason() != UsageReason::UnknownKey {
        return Err(format!("the reason is {:?}", error.reason()));
    }
    let text = error.to_string();
    if !text.contains("did you mean max_dimensions") || !text.contains("valid:") {
        return Err(format!("the message is {text}"));
    }
    Ok(())
}

#[test]
fn dx_2_a_value_of_the_wrong_type_names_its_key_and_not_its_value() -> TestResult {
    match Policy::from_toml("kind = \"image\"\nmax_dimensions = 2000.5\n") {
        Err(FileError::ValueType {
            key: "max_dimensions",
        }) => Ok(()),
        other => Err(format!(
            "expected ValueType for max_dimensions, got {other:?}"
        )),
    }
}

#[test]
fn dx_2_a_syntax_error_is_named_by_line_and_repeats_no_file_text() -> TestResult {
    let file = "kind = \"image\"\nsecret = \"hunter2\n";
    let error = match read_pairs(file) {
        Err(error) => error,
        Ok(_) => return Err("broken TOML was read".to_owned()),
    };
    let text = error.to_string();
    if !text.contains("line 2") || text.contains("hunter2") {
        return Err(format!("the syntax error is {text}"));
    }
    Ok(())
}

#[test]
fn host_2_one_policy_read_from_a_file_of_several_alternatives_is_refused() -> TestResult {
    match Policy::from_toml(
        "[[alternative]]\nkind = \"image\"\n\n[[alternative]]\nkind = \"pages\"\n",
    ) {
        Err(FileError::SeveralAlternatives) => Ok(()),
        other => Err(format!("expected SeveralAlternatives, got {other:?}")),
    }
}

#[test]
fn host_2_flags_lay_over_the_file_and_a_repeated_flag_stays_a_duplicate() -> TestResult {
    let file = vec![
        ("kind".to_owned(), "image".to_owned()),
        ("max_dimensions".to_owned(), "2000x2000".to_owned()),
    ];
    let flags = vec![("max_dimensions".to_owned(), "1000x1000".to_owned())];
    let merged = opencdr_policy_file::overlay(&file, &flags);
    let policy = Policy::from_pairs(
        merged
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
    )
    .map_err(|e| e.to_string())?;
    if policy.max_dimensions() != Some((1000, 1000)) {
        return Err(format!(
            "the flag did not override the file: {:?}",
            policy.max_dimensions()
        ));
    }
    let repeated = vec![
        ("max_dimensions".to_owned(), "1x1".to_owned()),
        ("max_dimensions".to_owned(), "2x2".to_owned()),
    ];
    let twice = opencdr_policy_file::overlay(&file, &repeated);
    match Policy::from_pairs(
        twice
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
    ) {
        Err(error) if error.reason() == UsageReason::DuplicateKey => Ok(()),
        other => Err(format!("a repeated flag was not a duplicate: {other:?}")),
    }
}

#[test]
fn host_2_a_policy_file_is_read_to_its_cap_and_no_further() -> TestResult {
    let mut endless = std::io::repeat(b'#');
    match opencdr_policy_file::read_policy_text(&mut endless) {
        Err(FileError::TooLarge { cap }) if cap == opencdr_policy_file::MAX_FILE_BYTES => Ok(()),
        other => Err(format!(
            "an endless file was not refused by its cap: {other:?}"
        )),
    }
}
