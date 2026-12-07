//! IMG-11 and the status-to-code table of ADR-0001 decision 8: one table, every row asserted against
//! its stable code string, the key that changes it, and its limit. The skip rule of decision 11 (a
//! refusal fact from an earlier attempt discards a later alternative of another kind) is checked
//! against the same table.

use opencdr_policy::{
    Code, DecodeOutcome, EarlierFact, Format, Kind, Permits, Source, encoder_outcome, fact_of,
    skip_refusal,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const NO_FLAGS: Permits = Permits {
    animation: false,
    pages: false,
};
const ANIMATED: Permits = Permits {
    animation: true,
    pages: false,
};
const PAGED: Permits = Permits {
    animation: false,
    pages: true,
};

/// The code, key and limit of a refusal, or the refusal's absence.
type Outcome = Option<(Code, Option<&'static str>)>;

fn outcome(status: i32, source: Source, permits: Permits) -> Outcome {
    match decoder_outcome(status, source, permits) {
        DecodeOutcome::Refused(rejected) => Some((rejected.code(), rejected.key())),
        DecodeOutcome::Success(_) => None,
    }
}

#[test]
fn img_11_decision_8_status_table_maps_every_row_to_its_stable_code() {
    // (status, source, permits, expected refusal). `None` is a finished decode.
    let table: [(i32, Source, Permits, Outcome); 18] = [
        (0, Source::Other, NO_FLAGS, None),
        (9, Source::Other, NO_FLAGS, None),
        (
            1,
            Source::Other,
            NO_FLAGS,
            Some((Code::MalformedInput, None)),
        ),
        (
            2,
            Source::Other,
            NO_FLAGS,
            Some((Code::UnsupportedInput, None)),
        ),
        (
            3,
            Source::Other,
            NO_FLAGS,
            Some((Code::DimensionsExceeded, Some("max_dimensions"))),
        ),
        (
            4,
            Source::Other,
            NO_FLAGS,
            Some((Code::PixelsExceeded, Some("max_pixels"))),
        ),
        (
            5,
            Source::Other,
            NO_FLAGS,
            Some((Code::AnimationNotAllowed, Some("kind"))),
        ),
        (5, Source::Other, ANIMATED, Some((Code::InvalidIr, None))),
        (
            6,
            Source::Other,
            NO_FLAGS,
            Some((Code::InternalError, None)),
        ),
        (
            7,
            Source::Other,
            NO_FLAGS,
            Some((Code::PagesNotAllowed, Some("kind"))),
        ),
        (7, Source::Other, PAGED, Some((Code::InvalidIr, None))),
        (
            8,
            Source::Other,
            NO_FLAGS,
            Some((Code::AlphaNotAllowed, Some("background"))),
        ),
        (10, Source::Other, NO_FLAGS, Some((Code::InvalidIr, None))),
        (
            11,
            Source::Tiff,
            NO_FLAGS,
            Some((Code::UnsupportedFormat, None)),
        ),
        (
            11,
            Source::Other,
            NO_FLAGS,
            Some((Code::InternalError, None)),
        ),
        (
            12,
            Source::Tiff,
            NO_FLAGS,
            Some((Code::UnsupportedColor, None)),
        ),
        (
            12,
            Source::Other,
            NO_FLAGS,
            Some((Code::UnsupportedColor, None)),
        ),
        (
            -1,
            Source::Tiff,
            NO_FLAGS,
            Some((Code::InternalError, None)),
        ),
    ];
    for (status, source, permits, expected) in table {
        assert_eq!(
            outcome(status, source, permits),
            expected,
            "status {status} from {source:?} with {permits:?}"
        );
    }
}

#[test]
fn img_11_decision_8_status_11_names_raw_only_from_the_tiff_decoder() -> TestResult {
    let DecodeOutcome::Refused(rejected) = decoder_outcome(11, Source::Tiff, NO_FLAGS) else {
        return Err("status 11 from tiff must refuse".into());
    };
    assert_eq!(rejected.input_format(), Some("raw"));
    assert!(
        rejected.render().contains(
            "camera RAW (input_format raw), which OpenCDR recognises but does not read yet"
        )
    );
    Ok(())
}

#[test]
fn img_11_decision_8_status_10_is_invalid_ir_in_0_1_x() -> TestResult {
    let DecodeOutcome::Refused(rejected) = decoder_outcome(10, Source::Other, NO_FLAGS) else {
        return Err("status 10 must refuse".into());
    };
    assert_eq!(rejected.code(), Code::InvalidIr);
    assert_eq!(rejected.key(), None);
    assert!(rejected.allowed().is_empty());
    Ok(())
}

#[test]
fn img_11_encoder_table_finishes_zero_and_names_output_format_for_one() {
    assert_eq!(encoder_outcome(0, Format::Tiff, CEILING), Ok(()));
    let not_available = encoder_outcome(1, Format::Tiff, CEILING)
        .err()
        .map(|rejected| (rejected.code(), rejected.key()));
    assert_eq!(
        not_available,
        Some((Code::OutputNotAvailable, Some("output_format")))
    );
    let internal = encoder_outcome(6, Format::Tiff, CEILING)
        .err()
        .map(|rejected| rejected.code());
    assert_eq!(internal, Some(Code::InternalError));
}

/// The classic TIFF ceiling, the limit the TIFF attempts run under in these tests.
const CEILING: u64 = opencdr_core::status::CLASSIC_TIFF_CEILING;

#[test]
fn res_3_encoder_status_2_is_output_bytes_exceeded_for_tiff_with_the_applied_limit() -> TestResult {
    let refused = encoder_outcome(2, Format::Tiff, CEILING)
        .err()
        .ok_or("status 2 from tiff must refuse")?;
    assert_eq!(refused.code(), Code::OutputBytesExceeded);
    assert_eq!(refused.key(), Some("max_output_bytes"));
    assert!(
        refused.render().contains("4095 MiB"),
        "the refusal must name the applied ceiling: {}",
        refused.render()
    );
    let other = encoder_outcome(2, Format::Png, CEILING)
        .err()
        .map(|rejected| rejected.code());
    assert_eq!(other, Some(Code::InternalError));
    Ok(())
}

#[test]
fn img_11_skip_facts_come_only_from_refusals_the_attempt_flags_exclude() {
    assert_eq!(
        fact_of(5, Source::Other, NO_FLAGS),
        Some(EarlierFact::Animated)
    );
    assert_eq!(fact_of(5, Source::Other, ANIMATED), None);
    assert_eq!(
        fact_of(7, Source::Other, NO_FLAGS),
        Some(EarlierFact::MultiPage)
    );
    assert_eq!(fact_of(7, Source::Other, PAGED), None);
    assert_eq!(
        fact_of(11, Source::Tiff, NO_FLAGS),
        Some(EarlierFact::CameraRaw)
    );
    assert_eq!(fact_of(11, Source::Other, NO_FLAGS), None);
}

#[test]
fn img_11_a_multi_page_fact_skips_every_kind_but_pages() -> TestResult {
    assert!(skip_refusal(EarlierFact::MultiPage, Kind::Pages).is_none());
    let image = skip_refusal(EarlierFact::MultiPage, Kind::Image).ok_or("image is skipped")?;
    assert_eq!(image.code(), Code::PagesNotAllowed);
    assert_eq!(image.key(), Some("kind"));
    assert_eq!(image.kind(), Some(Kind::Image));
    let animation =
        skip_refusal(EarlierFact::MultiPage, Kind::Animation).ok_or("animation is skipped")?;
    assert_eq!(animation.code(), Code::PagesNotAllowed);
    Ok(())
}

#[test]
fn img_11_an_animated_fact_skips_every_kind_but_animation_and_camera_raw_skips_all() -> TestResult {
    assert!(skip_refusal(EarlierFact::Animated, Kind::Animation).is_none());
    let pages = skip_refusal(EarlierFact::Animated, Kind::Pages).ok_or("pages is skipped")?;
    assert_eq!(pages.code(), Code::AnimationNotAllowed);
    for kind in Kind::ALL {
        let raw =
            skip_refusal(EarlierFact::CameraRaw, kind).ok_or("camera raw skips every kind")?;
        assert_eq!(raw.code(), Code::UnsupportedFormat);
        assert_eq!(raw.input_format(), Some("raw"));
    }
    Ok(())
}

/// The box the status tests fit a page into: the largest the policy can name, so a status names no tighter limit.
const CAPS: opencdr_policy::PageCaps = opencdr_policy::PageCaps {
    max_width: 65_535,
    max_height: 65_535,
    max_pixels: 4_294_967_296,
};

/// The decoder status table with the page box of [`CAPS`].
fn decoder_outcome(
    status: i32,
    source: opencdr_policy::Source,
    permits: opencdr_policy::Permits,
) -> opencdr_policy::DecodeOutcome {
    opencdr_policy::decoder_outcome(status, source, permits, CAPS)
}
