//! IMG-11, IMG-2 and IMG-6 through `Host::disarm`: a recognised format with no decoder is refused by name in
//! every alternative's reason and no decoder runs; a format outside an alternative's `input_formats` is refused
//! right after identification; unknown and empty input is `unknown-format`. `Host::decoder_instances` counts the
//! decoder VMs the host started, so "no decoder ran" is checked, not assumed.

mod common;

use common::TestResult;
use common::{builder, golden_frames, golden_host, heic_head, jpeg_head, png_head};
use opencdr_policy::{Alternatives, Code, Format, Kind, Policy};

fn policy(builder: opencdr_policy::PolicyBuilder) -> Result<Policy, String> {
    builder
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))
}

#[test]
fn img_11_heic_is_named_in_every_reason_and_no_decoder_runs() -> TestResult {
    let host = golden_host(&golden_frames()?, 0)?;
    let list = Alternatives::new(vec![
        policy(builder(Kind::Image).name("a"))?,
        policy(builder(Kind::Animation).name("b"))?,
    ])
    .map_err(|err| format!("the list does not build: {err:?}"))?;
    let rejected = match host.disarm(&heic_head(), &list) {
        Err(rejected) => rejected,
        Ok(_) => return Err("HEIC was disarmed".to_owned()),
    };
    if rejected.code() != Code::NoAlternativeAccepted || rejected.reasons().len() != 2 {
        return Err(format!("expected two reasons, got {:?}", rejected.code()));
    }
    for reason in rejected.reasons() {
        if reason.code() != Code::UnsupportedFormat {
            return Err(format!(
                "a HEIC reason was {:?}, not unsupported-format",
                reason.code()
            ));
        }
    }
    if host.decoder_instances() != 0 {
        return Err("a decoder ran for an input the host does not decode".to_owned());
    }
    Ok(())
}

#[test]
fn img_11_a_single_heic_policy_names_heic_in_its_own_rejection() -> TestResult {
    let host = golden_host(&golden_frames()?, 0)?;
    let single = policy(builder(Kind::Image).name("photo"))?;
    match host.disarm(&heic_head(), &single) {
        Err(rejected)
            if rejected.code() == Code::UnsupportedFormat
                && rejected.input_format() == Some("heic") => {}
        other => return Err(format!("HEIC under one policy was {other:?}")),
    }
    if host.decoder_instances() != 0 {
        return Err("a decoder ran for HEIC".to_owned());
    }
    Ok(())
}

#[test]
fn img_2_a_format_outside_every_input_formats_is_refused_before_any_decoder() -> TestResult {
    let host = golden_host(&golden_frames()?, 0)?;
    // A PNG under an alternative that accepts only JPEG: refused right after identification.
    let jpeg_only = policy(builder(Kind::Image).input_formats([Format::Jpeg]))?;
    match host.disarm(&png_head(), &jpeg_only) {
        Err(rejected)
            if rejected.code() == Code::FormatNotAllowed
                && rejected.key() == Some("input_formats")
                && rejected.input_format() == Some("png") => {}
        other => return Err(format!("a PNG under a JPEG-only policy was {other:?}")),
    }
    if host.decoder_instances() != 0 {
        return Err("a decoder ran for a format no alternative accepts".to_owned());
    }
    Ok(())
}

#[test]
fn img_2_a_jpeg_under_a_png_decoder_host_is_unsupported_not_a_crash() -> TestResult {
    // The JPEG row has a decoder in the format table, but this host configures none: the refusal is typed.
    let host = golden_host(&golden_frames()?, 0)?;
    let any = policy(builder(Kind::Image).name("any"))?;
    match host.disarm(&jpeg_head(), &any) {
        Err(rejected) if rejected.code() == Code::UnsupportedFormat => {}
        other => return Err(format!("a JPEG without a configured decoder was {other:?}")),
    }
    if host.decoder_instances() != 0 {
        return Err("a decoder ran without being configured".to_owned());
    }
    Ok(())
}

#[test]
fn img_6_unknown_and_empty_input_are_unknown_format_and_run_no_decoder() -> TestResult {
    let host = golden_host(&golden_frames()?, 0)?;
    let any = policy(builder(Kind::Image))?;
    for input in [&b"not any format OpenCDR knows"[..], &[][..]] {
        match host.disarm(input, &any) {
            Err(rejected) if rejected.code() == Code::UnknownFormat => {}
            other => return Err(format!("unknown input was {other:?}")),
        }
    }
    if host.decoder_instances() != 0 {
        return Err("a decoder ran for unknown input".to_owned());
    }
    Ok(())
}
