//! The alternatives loop's identify bookkeeping: one document, however many alternatives need the identification,
//! makes exactly one identify run (design §4.1 "Alternatives"; ADR-0001 decision 11).

use opencdr_policy::{Alternatives, Format, Kind, PolicyBuilder};

use crate::testkit::{TestResult, builder, golden_frames, golden_host, png_head};

#[test]
fn img_10_three_alternatives_that_need_the_identification_make_one_identify_run() -> TestResult {
    let host = golden_host(&golden_frames()?, 0)?;
    let policy = |b: PolicyBuilder| {
        b.build()
            .map_err(|err| format!("the policy does not build: {err:?}"))
    };
    // Three alternatives that all pass the input-size precheck and so reach the identification, and all refuse.
    let list = Alternatives::new(vec![
        policy(builder(Kind::Image).name("a").input_formats([Format::Jpeg]))?,
        policy(builder(Kind::Pages).name("b"))?,
        policy(builder(Kind::Image).name("c").input_formats([Format::Jpeg]))?,
    ])
    .map_err(|err| format!("the list does not build: {err:?}"))?;
    if host.disarm(&png_head(), &list).is_ok() {
        return Err("a list where every alternative refuses was disarmed".to_owned());
    }
    if host.identify_runs() != 1 {
        return Err(format!(
            "{} identify runs for one document, not 1",
            host.identify_runs()
        ));
    }
    Ok(())
}
