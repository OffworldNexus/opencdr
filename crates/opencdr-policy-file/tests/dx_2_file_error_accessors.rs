//! DX-2: a file error's text is rebuilt from its `what`, `key` and `change` accessors, so a surface reads
//! the parts and never the wording. A wrapped policy error keeps its own text, and no text names the file.

use opencdr_policy::Policy;
use opencdr_policy_file::{FileError, FromToml, MAX_FILE_BYTES, read_pairs, read_policy_text};

type TestResult = Result<(), String>;

/// The text rebuilt from the accessors: the head, then the key row and the change row when there are some.
fn rebuilt(error: &FileError) -> String {
    let mut text = format!("error[usage]: {}", error.what());
    if let Some(key) = error.key() {
        text.push_str(&format!("\n  key: {key}"));
    }
    if let Some(change) = error.change() {
        text.push_str(&format!("\n  change: {change}"));
    }
    text
}

fn refused<T>(result: Result<T, FileError>) -> Result<FileError, String> {
    result
        .err()
        .ok_or_else(|| "expected a file error".to_owned())
}

#[test]
fn dx_2_a_syntax_error_is_rebuilt_from_its_what_and_change() -> TestResult {
    let error = refused(read_pairs("kind = \"image\"\nsecret = \"hunter2\n"))?;
    if error.to_string() != rebuilt(&error) {
        return Err(format!("the rebuilt text differs: {error}"));
    }
    if error.to_string()
        != "error[usage]: the policy file is not valid TOML (line 2)\n  change: fix the syntax on that line"
    {
        return Err(format!("the syntax error is {error}"));
    }
    Ok(())
}

#[test]
fn dx_2_a_value_of_the_wrong_type_is_rebuilt_from_its_what_and_its_key() -> TestResult {
    let error = refused(Policy::from_toml(
        "kind = \"image\"\nmax_dimensions = 2000.5\n",
    ))?;
    if error.key() != Some("max_dimensions") || error.change().is_some() {
        return Err(format!("the key row or the change is wrong: {error}"));
    }
    if error.to_string() != rebuilt(&error)
        || !error.to_string().ends_with("\n  key: max_dimensions")
    {
        return Err(format!("the value-type text is {error}"));
    }
    Ok(())
}

#[test]
fn dx_2_a_mixed_forms_error_is_rebuilt_from_its_what_and_change() -> TestResult {
    let error = refused(read_pairs(
        "kind = \"image\"\n[[alternative]]\nkind = \"pages\"\n",
    ))?;
    if error != FileError::MixedForms || error.to_string() != rebuilt(&error) {
        return Err(format!("the mixed-forms text is {error}"));
    }
    if !error.to_string().contains("\n  change: keep one form") {
        return Err(format!("the mixed-forms change is missing: {error}"));
    }
    Ok(())
}

#[test]
fn dx_2_a_file_over_its_cap_is_rebuilt_from_its_cap() -> TestResult {
    let mut endless = std::io::repeat(b'#');
    let error = refused(read_policy_text(&mut endless))?;
    let expected = format!(
        "error[usage]: the policy file is larger than {MAX_FILE_BYTES} bytes\n  change: keep the policy under that size"
    );
    if error.to_string() != rebuilt(&error) || error.to_string() != expected {
        return Err(format!("the cap text is {error}"));
    }
    Ok(())
}

#[test]
fn dx_2_a_file_that_is_not_text_has_a_what_and_no_change() -> TestResult {
    let mut bytes: &[u8] = &[0xff, 0xfe, 0xfd];
    let error = refused(read_policy_text(&mut bytes))?;
    if error != FileError::NotText || error.change().is_some() {
        return Err(format!("expected NotText with no change, got {error}"));
    }
    if error.to_string() != "error[usage]: the policy file is not UTF-8 text" {
        return Err(format!("the text is {error}"));
    }
    Ok(())
}

#[test]
fn dx_2_the_fixed_file_errors_are_rebuilt_from_their_accessors() -> TestResult {
    let fixed = [
        FileError::Syntax { line: 0 },
        FileError::AlternativeNotATable,
        FileError::SeveralAlternatives,
        FileError::Unreadable,
    ];
    for error in &fixed {
        if error.to_string() != rebuilt(error) {
            return Err(format!("{error:?} is not rebuilt from its accessors"));
        }
    }
    if FileError::Unreadable.to_string()
        != "error[usage]: the policy file cannot be read\n  change: check its path"
    {
        return Err("the unreadable text changed".to_owned());
    }
    Ok(())
}

#[test]
fn dx_2_a_wrapped_policy_error_keeps_its_own_text_and_has_no_file_change() -> TestResult {
    let error = refused(Policy::from_toml(
        "kind = \"image\"\nmax_dimention = \"2000x2000\"\n",
    ))?;
    let FileError::Usage(usage) = &error else {
        return Err(format!("expected a wrapped usage error, got {error}"));
    };
    if error.to_string() != usage.to_string() || error.what() != usage.what() {
        return Err(format!(
            "the wrapped text is not the usage error's: {error}"
        ));
    }
    if error.change().is_some() || error.key().is_some() {
        return Err("a wrapped usage error has no file change or key".to_owned());
    }
    if !error.to_string().contains("did you mean max_dimensions")
        || !usage.valid().contains(&"max_dimensions")
    {
        return Err(format!(
            "the wrapped usage error lost its hint or valid list: {error}"
        ));
    }
    Ok(())
}
