//! IMG-5 and IMG-14 through `Host::disarm`: a decoder that refuses a shape the attempt does not permit (status 7
//! for several pages, status 5 for animation) yields a fact that skips every later alternative of another kind,
//! with the derived reason, and no decoder runs for it (ADR-0001 decision 11 (c); design §4.3). TIFF output is
//! not yet available, so the pages outcome is refused by the policy alone, and the test asserts that reason.

mod common;

use common::TestResult;
use common::{builder, echo_encoder, golden_frames, host, permit_decoder, png_head};
use opencdr_policy::{Alternatives, Code, Format, Kind, Policy};

fn policy(builder: opencdr_policy::PolicyBuilder) -> Result<Policy, String> {
    builder
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))
}

#[test]
fn img_5_several_pages_refused_as_image_skip_a_later_image_alternative_by_derived_reason()
-> TestResult {
    // The decoder writes pages only when the attempt permits them (options bit 3), and otherwise returns 7.
    let frames = golden_frames()?;
    let host = host(
        &[(Format::Png, permit_decoder(&frames, 3, 7))],
        &[(Format::Png, echo_encoder())],
    )?;
    let list = Alternatives::new(vec![
        policy(builder(Kind::Image).name("a"))?,
        policy(builder(Kind::Image).name("b"))?,
        policy(builder(Kind::Pages).name("c"))?,
    ])
    .map_err(|err| format!("the list does not build: {err:?}"))?;
    let rejected = match host.disarm(&png_head(), &list) {
        Err(rejected) => rejected,
        Ok(_) => return Err("a multi-page input was disarmed under image outcomes".to_owned()),
    };
    let reasons = rejected.reasons();
    let expected = [
        (Code::PagesNotAllowed, Some("kind")),
        (Code::PagesNotAllowed, Some("kind")),
        (Code::OutputNotAvailable, Some("output_format")),
    ];
    if reasons.len() != expected.len() {
        return Err(format!("expected three reasons, got {}", reasons.len()));
    }
    for (reason, (code, key)) in reasons.iter().zip(expected) {
        if reason.code() != code || reason.key() != key {
            return Err(format!(
                "a reason is {:?} {:?}",
                reason.code(),
                reason.key()
            ));
        }
    }
    // Only the first alternative's decoder ran: the second was skipped, the third refused by policy.
    if host.decoder_instances() != 1 {
        return Err(format!("{} decoders ran, not 1", host.decoder_instances()));
    }
    Ok(())
}

#[test]
fn img_14_an_animation_refused_as_image_skips_a_later_image_and_the_animation_outcome_runs()
-> TestResult {
    // The decoder writes frames only when the attempt permits animation (options bit 0), and otherwise returns 5.
    let frames = golden_frames()?;
    let host = host(
        &[(Format::Png, permit_decoder(&frames, 0, 5))],
        &[(Format::Png, echo_encoder())],
    )?;
    let list = Alternatives::new(vec![
        policy(builder(Kind::Image).name("a"))?,
        policy(builder(Kind::Image).name("b"))?,
        policy(builder(Kind::Animation).name("c"))?,
    ])
    .map_err(|err| format!("the list does not build: {err:?}"))?;
    let done = host
        .disarm(&png_head(), &list)
        .map_err(|rejected| format!("the animation outcome refused: {rejected:?}"))?;
    if done.matched.position() != 3 || done.matched.name() != "c" {
        return Err(format!(
            "matched is {} {:?}, not 3 c",
            done.matched.position(),
            done.matched.name()
        ));
    }
    // The decoder ran for "a" (refused with 5) and for "c" (accepted); "b" was skipped by the derived fact.
    if host.decoder_instances() != 2 {
        return Err(format!("{} decoders ran, not 2", host.decoder_instances()));
    }
    Ok(())
}
