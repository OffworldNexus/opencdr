//! IMG-10: an ordered list of one to eight alternatives, each naming a kind; effective names are
//! unique; when every alternative refuses, one rejection lists each refusal in order with its own
//! setting.

use opencdr_policy::{Alternatives, Code, Kind, Policy, Reason, Rejected, UsageReason};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn image() -> Result<Policy, opencdr_policy::UsageError> {
    Policy::builder().kind(Kind::Image).build()
}

#[test]
fn img_10_the_winning_alternative_reports_its_position_and_name() -> TestResult {
    let list = Alternatives::new(vec![
        image()?,
        Policy::builder().kind(Kind::Pages).name("scan").build()?,
    ])?;
    let winner = list.as_slice().get(1).ok_or("the second alternative")?;
    let matched = winner.matched();
    assert_eq!((matched.position(), matched.name()), (2, "scan"));
    Ok(())
}

#[test]
fn img_10_a_list_holds_one_to_eight_alternatives() -> TestResult {
    let one = Alternatives::new(vec![image()?])?;
    assert_eq!(one.as_slice().len(), 1);
    let eight = Alternatives::new((0..8).map(|_| image()).collect::<Result<Vec<_>, _>>()?)?;
    assert_eq!(eight.as_slice().len(), 8);
    Ok(())
}

#[test]
fn img_10_nine_alternatives_and_an_empty_list_are_usage_errors() -> TestResult {
    let nine = (0..9).map(|_| image()).collect::<Result<Vec<_>, _>>()?;
    let too_many = Alternatives::new(nine)
        .err()
        .ok_or("nine must be refused")?;
    assert_eq!(too_many.reason(), UsageReason::TooManyAlternatives);
    let empty = Alternatives::new(Vec::new())
        .err()
        .ok_or("empty must be refused")?;
    assert_eq!(empty.reason(), UsageReason::NoAlternatives);
    Ok(())
}

#[test]
fn img_10_unnamed_alternatives_take_their_position_as_name() -> TestResult {
    let list = Alternatives::new(vec![image()?, image()?])?;
    let names: Vec<&str> = list.iter().map(|alternative| alternative.name()).collect();
    assert_eq!(names, ["1", "2"]);
    let positions: Vec<u8> = list
        .iter()
        .map(|alternative| alternative.position())
        .collect();
    assert_eq!(positions, [1, 2]);
    Ok(())
}

#[test]
fn img_10_effective_names_must_be_unique_across_the_list() -> TestResult {
    let photo = Policy::builder().kind(Kind::Image).name("photo").build()?;
    let duplicate = Policy::builder().kind(Kind::Image).name("photo").build()?;
    let error = Alternatives::new(vec![photo, duplicate])
        .err()
        .ok_or("two alternatives named photo must be refused")?;
    assert_eq!(error.reason(), UsageReason::DuplicateName);
    assert!(
        error
            .to_string()
            .contains("alternatives 1 and 2 are both named photo")
    );
    let clash = Policy::builder().kind(Kind::Image).name("1").build()?;
    let second = Alternatives::new(vec![image()?, clash]).err();
    assert_eq!(
        second.map(|error| error.reason()),
        Some(UsageReason::DuplicateName)
    );
    Ok(())
}

#[test]
fn img_10_every_alternative_must_name_a_kind() -> TestResult {
    let error = Policy::from_pairs([("name", "photo")])
        .err()
        .ok_or("a policy without kind must be refused")?;
    assert_eq!(error.reason(), UsageReason::MissingKind);
    assert_eq!(error.valid(), &["image", "pages", "animation"]);
    Ok(())
}

#[test]
fn img_10_no_alternative_accepted_lists_one_reason_per_alternative_in_order() -> TestResult {
    let list = Alternatives::new(vec![
        Policy::builder().kind(Kind::Image).name("photo").build()?,
        Policy::builder()
            .kind(Kind::Animation)
            .name("loop")
            .build()?,
    ])?;
    let reasons: Vec<Reason> = list
        .iter()
        .map(|alternative| {
            let refusal = Rejected::new(Code::PagesNotAllowed).with_key("kind");
            Reason::new(alternative.position(), alternative.name(), &refusal)
        })
        .collect();
    let rejection = Rejected::no_alternative(reasons);
    assert_eq!(rejection.code(), Code::NoAlternativeAccepted);
    assert!(rejection.reasons().len() == 2);
    let first = rejection.reasons().first().ok_or("first reason")?;
    assert_eq!(
        (first.position(), first.name(), first.key()),
        (1, "photo", Some("kind"))
    );
    let second = rejection.reasons().get(1).ok_or("second reason")?;
    assert_eq!(second.position(), 2);
    assert_eq!(second.name(), "loop");
    assert!(!second.change().is_empty());
    assert!(rejection.render().contains("2 loop: pages-not-allowed"));
    Ok(())
}
