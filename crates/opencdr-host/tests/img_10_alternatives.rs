//! IMG-1 and IMG-10 through `Host::disarm`: the first alternative that accepts wins and says which it is; a list
//! of one behaves exactly as its single policy; and a list where every alternative refuses names each one, in
//! order, with its own key (ADR-0001 decision 11). Real identify and verifier modules, WAT decoder and encoder.

mod common;

use common::TestResult;
use common::{builder, golden_frames, golden_host, png_head};
use opencdr_host::Disarmed;
use opencdr_policy::{Alternatives, Code, Format, Kind, Policy};

fn policy(builder: opencdr_policy::PolicyBuilder) -> Result<Policy, String> {
    builder
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))
}

fn alternatives(policies: Vec<Policy>) -> Result<Alternatives, String> {
    Alternatives::new(policies).map_err(|err| format!("the list does not build: {err:?}"))
}

#[test]
fn img_1_a_png_disarms_end_to_end_through_the_first_alternative() -> TestResult {
    let frames = golden_frames()?;
    let host = golden_host(&frames, 0)?;
    let photo = policy(builder(Kind::Image).name("photo"))?;
    let done = host
        .disarm(&png_head(), &photo)
        .map_err(|rejected| format!("the PNG was refused: {rejected:?}"))?;
    let stream: Vec<u8> = frames.concat();
    if done.output != stream {
        return Err("the output is not the verified stream".to_owned());
    }
    if done.matched.position() != 1 || done.matched.name() != "photo" {
        return Err(format!(
            "matched is {} {:?}, not 1 photo",
            done.matched.position(),
            done.matched.name()
        ));
    }
    if done.format != Format::Png || done.background_applied {
        return Err("the output format or the background report is wrong".to_owned());
    }
    if done.pages.len() != 1 {
        return Err(format!("expected one page, got {:?}", done.pages));
    }
    Ok(())
}

#[test]
fn img_10_the_first_accepting_alternative_wins_and_names_itself() -> TestResult {
    let host = golden_host(&golden_frames()?, 0)?;
    let list = alternatives(vec![
        policy(builder(Kind::Image).name("photo"))?,
        policy(builder(Kind::Image).name("second"))?,
    ])?;
    let done: Disarmed = host
        .disarm(&png_head(), &list)
        .map_err(|rejected| format!("the list refused: {rejected:?}"))?;
    if done.matched.position() != 1 || done.matched.name() != "photo" {
        return Err("the first accepting alternative did not win".to_owned());
    }
    Ok(())
}

#[test]
fn img_10_a_still_goes_to_the_first_outcome_that_can_hold_it() -> TestResult {
    let host = golden_host(&golden_frames()?, 0)?;
    // A pages outcome first: PNG cannot hold pages, so it refuses the still and the image outcome takes it.
    let list = alternatives(vec![
        policy(builder(Kind::Pages).name("scan"))?,
        policy(builder(Kind::Image).name("photo"))?,
    ])?;
    let done = host
        .disarm(&png_head(), &list)
        .map_err(|rejected| format!("the list refused: {rejected:?}"))?;
    if done.matched.position() != 2 || done.matched.name() != "photo" {
        return Err(format!(
            "matched is {} {:?}, not 2 photo",
            done.matched.position(),
            done.matched.name()
        ));
    }
    Ok(())
}

#[test]
fn img_10_a_list_of_one_is_its_single_policy_on_success_and_on_refusal() -> TestResult {
    let host = golden_host(&golden_frames()?, 0)?;
    let ok = policy(builder(Kind::Image).name("only"))?;
    let single = host.disarm(&png_head(), &ok);
    let listed = host.disarm(&png_head(), &alternatives(vec![ok.clone()])?);
    match (single, listed) {
        (Ok(a), Ok(b)) if a == b => {}
        _ => return Err("a list of one did not equal its single policy on success".to_owned()),
    }

    let refusing = policy(
        builder(Kind::Image)
            .name("jpeg-only")
            .input_formats([Format::Jpeg]),
    )?;
    let single_refusal = host.disarm(&png_head(), &refusing);
    let listed_refusal = host.disarm(&png_head(), &alternatives(vec![refusing])?);
    match (single_refusal, listed_refusal) {
        (Err(a), Err(b)) if a == b && a.code() == Code::FormatNotAllowed => Ok(()),
        _ => Err("a list of one did not return its single policy's rejection unchanged".to_owned()),
    }
}

#[test]
fn img_10_when_every_alternative_refuses_each_reason_is_listed_in_order_with_its_key() -> TestResult
{
    let host = golden_host(&golden_frames()?, 0)?;
    let list = alternatives(vec![
        policy(builder(Kind::Image).name("a").input_formats([Format::Jpeg]))?,
        policy(builder(Kind::Pages).name("b"))?,
        policy(builder(Kind::Image).name("c").max_input_bytes(4))?,
    ])?;
    let rejected = match host.disarm(&png_head(), &list) {
        Err(rejected) => rejected,
        Ok(_) => return Err("a list where every alternative refuses was accepted".to_owned()),
    };
    if rejected.code() != Code::NoAlternativeAccepted {
        return Err(format!(
            "expected no-alternative-accepted, got {:?}",
            rejected.code()
        ));
    }
    let reasons = rejected.reasons();
    let want = [
        (1_u8, "a", Code::FormatNotAllowed, Some("input_formats")),
        (2, "b", Code::OutputNotAvailable, Some("output_format")),
        (3, "c", Code::InputBytesExceeded, Some("max_input_bytes")),
    ];
    if reasons.len() != want.len() {
        return Err(format!(
            "expected {} reasons, got {}",
            want.len(),
            reasons.len()
        ));
    }
    for (reason, (position, name, code, key)) in reasons.iter().zip(want) {
        if reason.position() != position
            || reason.name() != name
            || reason.code() != code
            || reason.key() != key
        {
            return Err(format!(
                "reason {position} is {} {} {:?} {:?}",
                reason.position(),
                reason.name(),
                reason.code(),
                reason.key()
            ));
        }
    }
    Ok(())
}
