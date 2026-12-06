//! WALL-3 and WALL-4 through `Host::disarm`. WALL-3: documents back to back share nothing: a decoder that stashes
//! a byte in its memory finds zeros in the next document's instance, and a refused document changes nothing for
//! the next. WALL-4: the same input and policy give identical bytes, and an identical rejection, on every run.

mod common;

use common::TestResult;
use common::{
    builder, decoder_module, echo_encoder, golden_frames, golden_host, host, png_head, writes,
};
use opencdr_host::Disarmed;
use opencdr_policy::{Alternatives, Format, Kind, Policy, Rejected};

/// A decoder that refuses to decode if byte 1000 of its memory is not zero, and sets it before it writes.
fn stashing_decoder() -> Result<String, String> {
    let (data, calls) = writes(&golden_frames()?);
    Ok(decoder_module(
        &data,
        &format!(
            "(if (i32.ne (i32.load8_u (i32.const 1000)) (i32.const 0)) (then (return (i32.const 1))))
             (i32.store8 (i32.const 1000) (i32.const 171))
             {calls} (i32.const 0)"
        ),
    ))
}

fn policy(builder: opencdr_policy::PolicyBuilder) -> Result<Policy, String> {
    builder
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))
}

#[test]
fn wall_3_documents_back_to_back_share_nothing() -> TestResult {
    let host = host(
        &[(Format::Png, stashing_decoder()?)],
        &[(Format::Png, echo_encoder())],
    )?;
    let any = policy(builder(Kind::Image))?;
    let first = host
        .disarm(&png_head(), &any)
        .map_err(|rejected| format!("first: {rejected:?}"))?;
    // A refused document in between: it changes nothing for the next.
    if host.disarm(b"not an image", &any).is_ok() {
        return Err("unknown bytes were disarmed".to_owned());
    }
    let second = host.disarm(&png_head(), &any).map_err(|rejected| {
        format!("the second document saw the first one's memory: {rejected:?}")
    })?;
    if first != second {
        return Err("the same document gave different results back to back".to_owned());
    }
    Ok(())
}

#[test]
fn wall_4_the_same_input_and_policy_give_identical_bytes_and_rejections_on_every_run() -> TestResult
{
    let host = golden_host(&golden_frames()?, 0)?;
    let success_list = Alternatives::new(vec![
        policy(builder(Kind::Pages).name("scan"))?,
        policy(builder(Kind::Image).name("photo"))?,
    ])
    .map_err(|err| format!("the list does not build: {err:?}"))?;
    let refusal_list = Alternatives::new(vec![
        policy(builder(Kind::Pages).name("a"))?,
        policy(
            builder(Kind::Animation)
                .name("b")
                .input_formats([Format::Jpeg]),
        )?,
    ])
    .map_err(|err| format!("the list does not build: {err:?}"))?;

    let mut successes: Vec<Disarmed> = Vec::new();
    let mut refusals: Vec<Option<Rejected>> = Vec::new();
    for _ in 0..3 {
        let done = host
            .disarm(&png_head(), &success_list)
            .map_err(|rejected| format!("{rejected:?}"))?;
        successes.push(done);
        refusals.push(
            host.disarm(&png_head(), &refusal_list)
                .err()
                .map(|rejected| *rejected),
        );
    }
    let Some(first) = successes.first() else {
        return Err("no run happened".to_owned());
    };
    if successes.iter().any(|done| done != first) {
        return Err("two runs of one document disagreed on the bytes".to_owned());
    }
    let Some(first_refusal) = refusals.first() else {
        return Err("no refusal run happened".to_owned());
    };
    if first_refusal.is_none() {
        return Err("the refusal list was disarmed".to_owned());
    }
    if refusals.iter().any(|refusal| refusal != first_refusal) {
        return Err("two runs of one document disagreed on the rejection".to_owned());
    }
    Ok(())
}
