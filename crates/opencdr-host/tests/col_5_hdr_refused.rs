//! COL-5 in 0.1.x through `Host::disarm` (owner decision #258, ADR-0002 decision 3 as amended): HDR input (a PNG
//! `cICP` of PQ or HLG) is refused as `unsupported-color` before any IR, under the default policy and under an explicit
//! `tone_mapping = none`, and it skips every later alternative with no further decoder run. The allowed path, an sRGB
//! source, is disarmed with no tone mapping reported.

mod common;

use common::png::png_host;
use common::{TestResult, builder};
use opencdr_policy::{Alternatives, Code, Format, Kind, Policy, SourceColour, ToneMapping};
use opencdr_testkit::pngs;

/// A 4 × 3 gray PNG that declares `cicp` as its colour description.
fn png_with_cicp(cicp: [u8; 4]) -> Vec<u8> {
    pngs::build(
        (4, 3),
        (0, 8),
        false,
        &(0..12).collect::<Vec<u8>>(),
        &[pngs::chunk(b"cICP", &cicp)],
    )
}

/// The PNG policy under `tone_mapping`: the default when `explicit_none` is false, or the explicit `none`.
fn png_policy(explicit_none: bool) -> Result<Policy, String> {
    let mut built = builder(Kind::Image).output_format(Format::Png);
    if explicit_none {
        built = built.tone_mapping(ToneMapping::None);
    }
    built.build().map_err(|error| format!("{error:?}"))
}

fn policy_named(name: &str) -> Result<Policy, String> {
    builder(Kind::Image)
        .output_format(Format::Png)
        .name(name)
        .build()
        .map_err(|error| format!("{error:?}"))
}

#[test]
fn col_5_pq_and_hlg_sources_are_unsupported_colour_under_the_default_and_none() -> TestResult {
    let host = png_host()?;
    for cicp in [[9, 16, 0, 1], [9, 18, 0, 1]] {
        for explicit_none in [false, true] {
            let input = png_with_cicp(cicp);
            match host.disarm(&input, &png_policy(explicit_none)?) {
                Err(rejected)
                    if rejected.code() == Code::UnsupportedColor && rejected.key().is_none() => {}
                Err(rejected) => {
                    return Err(format!(
                        "{cicp:?} (none: {explicit_none}) refused as {:?}",
                        rejected.code()
                    ));
                }
                Ok(disarmed) => {
                    return Err(format!(
                        "{cicp:?} (none: {explicit_none}) was released with tone mapping {:?}",
                        disarmed.tone_mapping_applied
                    ));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn col_5_an_hdr_source_skips_every_later_alternative_without_a_decoder_run() -> TestResult {
    let host = png_host()?;
    let list = Alternatives::new(vec![policy_named("first")?, policy_named("second")?])
        .map_err(|error| format!("the list does not build: {error:?}"))?;
    let before = host.decoder_instances();
    let input = png_with_cicp([9, 16, 0, 1]);
    let rejected = match host.disarm(&input, &list) {
        Err(rejected) => rejected,
        Ok(_) => return Err("a PQ input was disarmed".to_owned()),
    };
    let codes: Vec<Code> = rejected
        .reasons()
        .iter()
        .map(|reason| reason.code())
        .collect();
    if codes != [Code::UnsupportedColor, Code::UnsupportedColor] {
        return Err(format!("the reasons were {codes:?}"));
    }
    if host.decoder_instances().checked_sub(before) != Some(1) {
        return Err("a later alternative ran a decoder after status 12".to_owned());
    }
    Ok(())
}

#[test]
fn col_5_an_srgb_source_is_disarmed_with_no_tone_mapping_reported() -> TestResult {
    let host = png_host()?;
    let input = png_with_cicp([1, 13, 0, 1]);
    let disarmed = host
        .disarm(&input, &png_policy(true)?)
        .map_err(|rejected| format!("the sRGB source is refused: {:?}", rejected.code()))?;
    if disarmed.tone_mapping_applied.is_some() {
        return Err("a tone mapping is reported in 0.1.x".to_owned());
    }
    if disarmed.source_color_space != Some(SourceColour::Srgb) {
        return Err(format!(
            "the source is reported as {:?}",
            disarmed.source_color_space
        ));
    }
    Ok(())
}
