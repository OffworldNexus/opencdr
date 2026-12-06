//! IMG-13 through `Host::disarm`: each alternative stands alone. Its budgets are its own, so an alternative that
//! exhausts its fuel or its output cap does not spend the next one's budget, and a refused attempt leaves no
//! partial output behind (ADR-0001 decision 11, ADR-0003 decision 11). Real modules; the flagged decoder reads
//! its behaviour from the document.

mod common;

use common::TestResult;
use common::{builder, echo_encoder, flagged_decoder, flagged_input, golden_frames};
use opencdr_host::Host;
use opencdr_policy::{Alternatives, Code, Format, Kind, Policy};

fn host() -> Result<Host, String> {
    let frames = golden_frames()?;
    common::host(
        &[(Format::Png, flagged_decoder(&frames))],
        &[(Format::Png, echo_encoder())],
    )
}

fn policy(builder: opencdr_policy::PolicyBuilder) -> Result<Policy, String> {
    builder
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))
}

#[test]
fn img_13_an_alternative_that_exhausts_its_fuel_does_not_spend_the_next_one() -> TestResult {
    let host = host()?;
    let heavy = flagged_input(2);
    let tight = policy(builder(Kind::Image).name("tight").max_fuel(100_000))?;
    let roomy = policy(builder(Kind::Image).name("roomy"))?;

    // Alone, the tight alternative stops on its own fuel.
    let alone = host.disarm(&heavy, &tight);
    match alone {
        Err(rejected)
            if rejected.code() == Code::FuelExceeded && rejected.key() == Some("max_fuel") => {}
        other => return Err(format!("the tight alternative alone was {other:?}")),
    }

    // In a list, the second alternative still gets its own fuel and wins.
    let list = Alternatives::new(vec![tight, roomy])
        .map_err(|err| format!("the list does not build: {err:?}"))?;
    let done = host
        .disarm(&heavy, &list)
        .map_err(|rejected| format!("the roomy alternative was refused: {rejected:?}"))?;
    if done.matched.position() != 2 || done.matched.name() != "roomy" {
        return Err(format!(
            "matched is {} {:?}",
            done.matched.position(),
            done.matched.name()
        ));
    }
    Ok(())
}

#[test]
fn img_13_a_refused_attempt_leaves_no_partial_output_behind() -> TestResult {
    let frames = golden_frames()?;
    let host = host()?;
    let stream: Vec<u8> = frames.concat();
    let capped = policy(builder(Kind::Image).name("capped").max_output_bytes(40))?;
    let roomy = policy(builder(Kind::Image).name("roomy"))?;

    // The capped attempt writes its first frame to the output, then is refused on the second.
    match host.disarm(&flagged_input(0), &capped) {
        Err(rejected) if rejected.code() == Code::OutputBytesExceeded => {}
        other => return Err(format!("the capped alternative alone was {other:?}")),
    }

    let list = Alternatives::new(vec![capped, roomy])
        .map_err(|err| format!("the list does not build: {err:?}"))?;
    let done = host
        .disarm(&flagged_input(0), &list)
        .map_err(|rejected| format!("the list refused: {rejected:?}"))?;
    if done.output != stream {
        return Err(
            "the second alternative's output carries the refused attempt's bytes".to_owned(),
        );
    }
    Ok(())
}
