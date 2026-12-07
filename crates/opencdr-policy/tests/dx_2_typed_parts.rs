//! DX-2: the typed parts of a rejection and of a usage error are enough to rebuild their text. Each
//! `Display` or `render()` is the same string as the one built from the accessors a renderer reads, so
//! the wording stays with its owner and no surface needs to parse it.

use opencdr_policy::{
    Alternatives, Code, Kind, LimitValue, Policy, Reason, Rejected, identify_refusal,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn dx_2_a_rejection_text_is_rebuilt_from_its_what_why_and_change() {
    let rejected = Rejected::exceeded(
        Code::MemoryExceeded,
        "max_memory",
        LimitValue::Bytes(268_435_456),
    );
    let rebuilt = format!(
        "error[{}]: {}\n  why: {}\n  change: {}",
        rejected.code(),
        rejected.what(),
        rejected.why().unwrap_or_default(),
        rejected.change()
    );
    assert_eq!(rejected.render(), rebuilt);
    assert_eq!(rejected.to_string(), rebuilt);
    assert!(rebuilt.ends_with("\n  why: max_memory is 256 MiB\n  change: a larger --max-memory"));
}

#[test]
fn dx_2_a_no_alternative_rejection_is_rebuilt_from_each_reasons_accessors() -> TestResult {
    let image = Policy::builder().kind(Kind::Image).build()?;
    let heic = identify_refusal(&image, 7).ok_or("heic must be refused")?;
    let memory = Rejected::exceeded(
        Code::MemoryExceeded,
        "max_memory",
        LimitValue::Bytes(268_435_456),
    );
    let list = Rejected::no_alternative(vec![
        Reason::new(1, "small", &memory),
        Reason::new(2, "image", &heic),
    ]);
    let mut rebuilt = format!("error[{}]: {}", list.code(), list.what());
    for reason in list.reasons() {
        rebuilt.push_str(&format!(
            "\n  {} {}: {}: {}",
            reason.position(),
            reason.name(),
            reason.code(),
            reason.what()
        ));
        if let Some(why) = reason.why() {
            rebuilt.push_str(&format!(" ({why})"));
        }
        rebuilt.push_str(&format!("\n    change: {}", reason.change()));
    }
    assert_eq!(list.render(), rebuilt);
    assert_eq!(list.what(), "none of the 2 alternatives accepts this input");
    let whys: Vec<Option<&str>> = list.reasons().iter().map(Reason::why).collect();
    assert_eq!(whys, [Some("max_memory is 256 MiB"), None]);
    Ok(())
}

#[test]
fn dx_2_a_usage_error_text_is_rebuilt_from_its_what_echo_hint_and_valid_list() -> TestResult {
    let error = Policy::from_pairs([("kind", "image"), ("channels", "cmyk")])
        .err()
        .ok_or("cmyk must be a usage error")?;
    let mut rebuilt = format!("error[usage]: {}", error.what());
    if let Some(notes) = error.notes_clause() {
        rebuilt.push_str(&format!(" ({notes})"));
    }
    if let Some(hint) = error.hint_clause() {
        rebuilt.push_str(&format!("; {hint}"));
    }
    if let Some(valid) = error.valid_list() {
        rebuilt.push_str(&format!("; valid: {valid}"));
    }
    assert_eq!(error.to_string(), rebuilt);
    assert_eq!(format!("error[usage]: {}", error.body()), error.to_string());
    assert_eq!(error.notes_clause().as_deref(), Some("got \"cmyk\""));
    assert_eq!(error.hint_clause(), None);
    assert!(error.valid_list().is_some_and(|list| list.contains("rgba")));
    assert_eq!(error.what(), "channels: not one of the valid choices");
    assert!(
        error
            .to_string()
            .starts_with("error[usage]: channels: not one of the valid choices (got \"cmyk\")"),
        "{error}"
    );
    assert!(error.valid().contains(&"rgba"));
    Ok(())
}

#[test]
fn dx_2_a_usage_error_detail_names_the_items_and_is_a_part_of_its_text() -> TestResult {
    let photo = || Policy::builder().kind(Kind::Image).name("photo").build();
    let error = Alternatives::new(vec![photo()?, photo()?])
        .err()
        .ok_or("two alternatives named photo must be refused")?;
    let detail = error.detail().ok_or("the duplicate name names its items")?;
    assert!(
        detail.contains("alternatives 1 and 2 are both named photo"),
        "{detail}"
    );
    assert!(
        error
            .to_string()
            .starts_with(&format!("error[usage]: {}", error.what()))
    );
    assert!(error.to_string().contains(detail), "{error}");
    Ok(())
}
