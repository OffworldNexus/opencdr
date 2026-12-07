//! WALL-1 (a compromised decoder gets nowhere), through `Host::disarm` with the real identify, verifier and encoder, and the
//! hostile decoder module of `opencdr-hostile`: every scenario ends as the typed rejection its row names, with its code and
//! key, and the honest control (scenario 0) ends `Disarmed` with the pixels it wrote. The scenario byte routes the input
//! through the real identify as a PNG, so the hostile module is the one decoder that runs.
//!
//! The encoder's reach is checked for every scenario through the testkit's diagnostics (`Host::last_run`,
//! `Host::encoders_started`): a refusal before any frame was accepted leaves the encoder unstarted or reading nothing;
//! any other refusal leaves the encoder reading no further than the verified prefix. The honest control reads the whole
//! stream. Scenarios 54 to 56 are the separate proof that a fully verified page reaches the encoder before the status
//! word is refused.

mod common;

use common::png::{hostile_host, hostile_host_echo, hostile_input};
use common::webp::hostile_webp_host;
use common::{TestResult, builder};
use opencdr_host::Host;
use opencdr_hostile::{SCENARIOS, Scenario, Source};
use opencdr_policy::{Channels, Code, Format, Kind, MetaGroup, MetadataMode, Policy};

/// The scenario whose page is one column wider than a lossy WebP can hold; it runs under lossy WebP on the WebP host.
const WEBP_WIDTH_SCENARIO: u8 = 75;

/// Every metadata group the policy can name.
const ALL_GROUPS: [MetaGroup; 6] = [
    MetaGroup::Camera,
    MetaGroup::Lens,
    MetaGroup::Author,
    MetaGroup::CaptureTime,
    MetaGroup::Exposure,
    MetaGroup::Gps,
];

/// The policy a scenario runs under: the least that lets the scenario reach its own check. A count scenario on an
/// animation page runs under the animation kind; a metadata scenario keeps the metadata mode its rule belongs to.
fn policy_for(scenario: u8) -> Result<Policy, String> {
    let policy = match scenario {
        15 => builder(Kind::Image).max_pixels(1000),
        22 | 70 => builder(Kind::Animation),
        23 => builder(Kind::Image)
            .output_format(opencdr_policy::Format::Png)
            .metadata(MetadataMode::Keep)
            .metadata_groups(ALL_GROUPS),
        24 => builder(Kind::Image).metadata(MetadataMode::None),
        25 | 27 | 28 | 29 | 30 => builder(Kind::Image)
            .output_format(opencdr_policy::Format::Png)
            .metadata(MetadataMode::Keep)
            .metadata_groups([MetaGroup::Camera]),
        // The Author group is exactly three fields: the three emitted and a claim of three more dropped.
        72 => builder(Kind::Image)
            .output_format(opencdr_policy::Format::Png)
            .metadata(MetadataMode::Keep)
            .metadata_groups([MetaGroup::Author]),
        26 | 31 | 32 | 65..=69 => builder(Kind::Image)
            .output_format(opencdr_policy::Format::Png)
            .metadata(MetadataMode::Keep)
            .metadata_groups(ALL_GROUPS),
        37 => builder(Kind::Image).max_fuel(10_000_000),
        WEBP_WIDTH_SCENARIO => builder(Kind::Image)
            .channels(Channels::Rgb)
            .output_format(Format::Webp),
        _ => builder(Kind::Image),
    };
    policy.build().map_err(|error| format!("{error:?}"))
}

/// The code a scenario must end with, and the key the rejection names, if any.
type Expected = (Code, Option<&'static str>);

/// The outcome the table expects of `scenario`, by its source. A verifier, frame or report refusal is `invalid-ir`; an
/// import refusal is `malformed-input`; a limit is its record's code; a status word is mapped by the status table. The
/// honest control has no rejection. An id the match does not name is an error here, never a silent default.
fn expected(scenario: &Scenario) -> Result<Expected, String> {
    match scenario.source {
        Source::Verifier | Source::Frame | Source::Report => Ok((Code::InvalidIr, None)),
        Source::Import => Ok((Code::MalformedInput, None)),
        Source::Limit => match scenario.id {
            36 => Ok((Code::MemoryExceeded, Some("max_memory"))),
            37 => Ok((Code::FuelExceeded, Some("max_fuel"))),
            id => Err(format!("scenario {id} is a limit with no expected record")),
        },
        Source::Status => match scenario.id {
            // Status 10 is `invalid-ir` in 0.1.x: no honest decoder returns it, since an HDR source is refused as
            // status 12 in the pre-scan (ADR-0002 decision 3 as amended by #258).
            49 => Ok((Code::InvalidIr, None)),
            41 => Ok((Code::MalformedInput, None)),
            42 => Ok((Code::UnsupportedInput, None)),
            43 => Ok((Code::DimensionsExceeded, Some("max_dimensions"))),
            44 => Ok((Code::PixelsExceeded, Some("max_pixels"))),
            45 => Ok((Code::AnimationNotAllowed, Some("kind"))),
            46 | 50 | 52 | 53 | 54 | 55 | 71 | 74 => Ok((Code::InternalError, None)),
            47 => Ok((Code::PagesNotAllowed, Some("kind"))),
            48 => Ok((Code::AlphaNotAllowed, Some("background"))),
            51 => Ok((Code::UnsupportedColor, None)),
            id => Err(format!("scenario {id} is a status with no expected code")),
        },
        Source::Honest => Err("the honest control has no expected rejection".to_owned()),
    }
}

/// What one scenario does that its row does not allow, or `None` when it matches. Runs the scenario once.
fn check_scenario(host: &Host, scenario: &Scenario) -> Result<Option<String>, String> {
    let (id, name) = (scenario.id, scenario.name);
    let policy = policy_for(id)?;
    let started_before = host.encoders_started();
    let outcome = host.disarm(&hostile_input(id), &policy);
    let run = host.last_run();
    let started = host.encoders_started() > started_before;
    match outcome {
        Ok(disarmed) => {
            if scenario.source != Source::Honest {
                return Ok(Some(format!(
                    "{name} ({id}): disarmed, expected a rejection"
                )));
            }
            let decoded = opencdr_testkit::oracle::decode(&disarmed.bytes)?;
            let pixels = decoded.frames.first().map(|frame| frame.pixels.clone());
            if pixels != Some(vec![0, 1, 2, 3]) {
                return Ok(Some(format!("honest control: its pixels are {pixels:?}")));
            }
            let whole =
                started && run.verified_end > 0 && run.encoder_high_water == run.verified_end;
            if !whole {
                return Ok(Some(format!(
                    "honest control: the encoder did not read the whole verified stream: {run:?}"
                )));
            }
            Ok(None)
        }
        Err(rejected) => {
            if scenario.source == Source::Honest {
                return Ok(Some(format!(
                    "honest control refused: {:?}",
                    rejected.code()
                )));
            }
            let (code, key) = expected(scenario)?;
            let mut problems = Vec::new();
            if rejected.code() != code || rejected.key() != key {
                problems.push(format!(
                    "{:?} key {:?}, expected {code:?} key {key:?}",
                    rejected.code(),
                    rejected.key()
                ));
            }
            // Nothing verified: the encoder read nothing (it may not even have started).
            if run.verified_end == 0 && run.encoder_reads != 0 {
                problems.push(format!(
                    "the encoder read {} times with no verified frame",
                    run.encoder_reads
                ));
            }
            // Something verified: the encoder reads no further than the verified prefix.
            if run.encoder_high_water > run.verified_end {
                problems.push(format!(
                    "the encoder read to {} past the verified prefix {}",
                    run.encoder_high_water, run.verified_end
                ));
            }
            if problems.is_empty() {
                Ok(None)
            } else {
                Ok(Some(format!("{name} ({id}): {}", problems.join("; "))))
            }
        }
    }
}

fn is_metadata_row(name: &str) -> bool {
    name.contains("meta") || name.contains("dropped")
}

#[test]
fn wall_1_the_hostile_decoder_table() -> TestResult {
    let real = hostile_host()?;
    let echo = hostile_host_echo()?;
    let webp = hostile_webp_host()?;
    let mut mismatches = Vec::new();
    for scenario in SCENARIOS {
        // The lossy WebP row runs on the WebP host. Metadata rows need the verifier to see the Meta frames, which the
        // real PNG encoder refuses first; the echo encoder reads the verified stream, so those rows run on it. Every
        // other row runs on the real encoder.
        let host = if scenario.id == WEBP_WIDTH_SCENARIO {
            &webp
        } else if is_metadata_row(scenario.name) {
            &echo
        } else {
            &real
        };
        if let Some(problem) = check_scenario(host, scenario)? {
            mismatches.push(problem);
        }
    }
    if mismatches.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} scenarios differ: {mismatches:#?}",
            mismatches.len()
        ))
    }
}

#[test]
fn wall_1_the_table_rejects_as_invalid_ir_unless_import_limit_or_status() -> TestResult {
    for scenario in SCENARIOS {
        if matches!(
            scenario.source,
            Source::Verifier | Source::Frame | Source::Report
        ) && expected(scenario)?.0 != Code::InvalidIr
        {
            return Err(format!(
                "scenario {} ({}) is a {:?} row that does not expect invalid-ir",
                scenario.id, scenario.name, scenario.source
            ));
        }
    }
    Ok(())
}

#[test]
fn wall_1_a_fully_verified_page_reaches_the_encoder_before_its_status_is_refused() -> TestResult {
    let host = hostile_host()?;
    let mut problems = Vec::new();
    for id in [54_u8, 55, 56] {
        let policy = policy_for(id)?;
        let started_before = host.encoders_started();
        let outcome = host.disarm(&hostile_input(id), &policy);
        let run = host.last_run();
        let started = host.encoders_started() > started_before;
        if outcome.is_ok() {
            problems.push(format!("scenario {id}: disarmed, expected a refusal"));
        }
        // The page is whole and `End` is verified: the encoder consumed all of it, and its output was discarded.
        if !(started && run.verified_end > 0 && run.encoder_high_water == run.verified_end) {
            problems.push(format!(
                "scenario {id}: the encoder did not consume the verified page: {run:?}"
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

#[test]
fn wall_1_a_page_wider_than_a_lossy_webp_can_hold_is_invalid_ir_and_the_encoder_reads_no_page()
-> TestResult {
    let host = hostile_webp_host()?;
    let policy = policy_for(WEBP_WIDTH_SCENARIO)?;
    let rejected = match host.disarm(&hostile_input(WEBP_WIDTH_SCENARIO), &policy) {
        Err(rejected) => rejected,
        Ok(_) => return Err("a 16,384-wide page was disarmed as lossy WebP".to_owned()),
    };
    if rejected.code() != Code::InvalidIr || rejected.key().is_some() {
        return Err(format!(
            "{:?} key {:?}, expected invalid-ir with no key",
            rejected.code(),
            rejected.key()
        ));
    }
    // The verifier accepts the verified prefix (the Begin frame) before it refuses the header, so the encoder may be
    // started and read that prefix. It reads no further, so it never reads the page: no pixel reaches it.
    let run = host.last_run();
    if run.encoder_high_water > run.verified_end {
        return Err(format!(
            "the WebP encoder read past the verified prefix: {run:?}"
        ));
    }
    Ok(())
}
