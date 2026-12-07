//! HOST-2 and DX-2 through the public crate: the quickstart's three lines disarm a real PNG, an alternatives list
//! reports the alternative that matched, a policy with no budgets runs under the generated defaults, and a refusal names
//! what it refused. Every test runs the real identify, verifier, PNG decoder and PNG encoder modules.

use opencdr::{Alternatives, Code, Engine, Format, Kind, Policy, disarm};
use opencdr_testkit::oracle;
use opencdr_testkit::pngs;

type TestResult = Result<(), String>;

/// A grey 8-bit PNG of `width × height` samples, each `(x * 7 + y * 3) mod 256`.
fn grey_png(width: u32, height: u32) -> (Vec<u8>, Vec<u8>) {
    let samples: Vec<u8> = (0..width.saturating_mul(height))
        .map(|index| {
            let row = index.checked_div(width).unwrap_or(0);
            u8::try_from(
                index
                    .saturating_mul(7)
                    .saturating_add(row.saturating_mul(3))
                    % 256,
            )
            .unwrap_or(0)
        })
        .collect();
    (
        pngs::build((width, height), (0, 8), false, &samples, &[]),
        samples,
    )
}

#[test]
fn host_2_the_quickstart_disarms_a_png_in_three_lines() -> TestResult {
    let (upload, samples) = grey_png(16, 12);
    // The quickstart's policy, with PNG output: lossy WebP is not offered in this release.
    let policy = Policy::builder()
        .kind(Kind::Image)
        .max_dimensions(2048, 2048)
        .output_format(Format::Png)
        .build()
        .map_err(|e| e.to_string())?;
    let clean = disarm(&upload, &policy).map_err(|r| r.to_string())?;

    if clean.matched.position() != 1 {
        return Err(format!("matched {}", clean.matched.position()));
    }
    let decoded = oracle::decode(&clean.bytes)?;
    if (decoded.width, decoded.height) != (16, 12) {
        return Err(format!(
            "the output is {}x{}",
            decoded.width, decoded.height
        ));
    }
    let pixels = decoded.frames.first().ok_or("no frame")?.pixels.clone();
    // `channels = auto` keeps RGB unless the source has alpha (design §1): each grey sample is three equal channels.
    let rgb: Vec<u8> = samples
        .iter()
        .flat_map(|sample| [*sample, *sample, *sample])
        .collect();
    if pixels != rgb {
        return Err("the output pixels differ from the input pixels".to_owned());
    }
    if clean.encoder.name != opencdr_guest_png::ENCODER_PIN.0 {
        return Err(format!("encoder {}", clean.encoder.name));
    }
    Ok(())
}

#[test]
fn host_2_an_engine_disarms_many_documents_and_names_the_matched_alternative() -> TestResult {
    let (upload, _) = grey_png(8, 8);
    let engine = Engine::new().map_err(|e| e.to_string())?;
    let photo = Policy::builder()
        .name("photo")
        .kind(Kind::Image)
        .max_dimensions(4, 4)
        .oversize(opencdr::Oversize::Reject)
        .output_format(Format::Png)
        .build()
        .map_err(|e| e.to_string())?;
    let wide = Policy::builder()
        .name("wide")
        .kind(Kind::Image)
        .output_format(Format::Png)
        .build()
        .map_err(|e| e.to_string())?;
    let list = Alternatives::new(vec![photo, wide]).map_err(|e| e.to_string())?;
    for _ in 0..2 {
        let done = engine.disarm(&upload, &list).map_err(|r| r.to_string())?;
        if done.matched.position() != 2 || done.matched.name() != "wide" {
            return Err(format!(
                "matched {} {}",
                done.matched.position(),
                done.matched.name()
            ));
        }
    }
    Ok(())
}

#[test]
fn host_2_a_list_where_every_alternative_refuses_names_each_reason() -> TestResult {
    let (upload, _) = grey_png(8, 8);
    let engine = Engine::new().map_err(|e| e.to_string())?;
    let tiny = Policy::builder()
        .name("tiny")
        .kind(Kind::Image)
        .max_dimensions(2, 2)
        .oversize(opencdr::Oversize::Reject)
        .output_format(Format::Png)
        .build()
        .map_err(|e| e.to_string())?;
    // `pages` refuses a single still: its default output is TIFF, which this release does not offer.
    let paged = Policy::builder()
        .name("paged")
        .kind(Kind::Pages)
        .build()
        .map_err(|e| e.to_string())?;
    let list = Alternatives::new(vec![tiny, paged]).map_err(|e| e.to_string())?;
    let rejected = match engine.disarm(&upload, &list) {
        Err(rejected) => rejected,
        Ok(_) => return Err("both alternatives accepted an 8x8 image under a 2x2 box".to_owned()),
    };
    if rejected.code() != Code::NoAlternativeAccepted || rejected.reasons().len() != 2 {
        return Err(format!(
            "code {} with {} reasons",
            rejected.code(),
            rejected.reasons().len()
        ));
    }
    let first = rejected.reasons().first().ok_or("no first reason")?;
    if first.code() != Code::DimensionsExceeded || first.key() != Some("max_dimensions") {
        return Err(format!(
            "the first reason is {} {:?}",
            first.code(),
            first.key()
        ));
    }
    Ok(())
}

#[test]
fn dx_2_a_heic_input_is_refused_by_name_without_reading_its_bytes() -> TestResult {
    // An inert `ftyp` box that names HEIC: the identify guest recognises the signature and refuses it by name.
    let heic = b"\x00\x00\x00\x18ftypheic\x00\x00\x00\x00mif1heic".to_vec();
    let policy = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .build()
        .map_err(|e| e.to_string())?;
    let rejected = match disarm(&heic, &policy) {
        Err(rejected) => rejected,
        Ok(_) => return Err("a HEIC input was disarmed".to_owned()),
    };
    if rejected.code() != Code::UnsupportedFormat || rejected.input_format() != Some("heic") {
        return Err(format!("{} {:?}", rejected.code(), rejected.input_format()));
    }
    Ok(())
}

#[test]
fn host_2_a_policy_with_no_budgets_runs_under_the_generated_defaults() -> TestResult {
    let policy = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .build()
        .map_err(|e| e.to_string())?;
    // The defaults are the model's, generated (ADR-0003 decision 10): a policy that names no budget resolves to exactly them.
    let limits = policy.resolved_limits();
    if limits != opencdr::resource::generated_defaults() {
        return Err(format!(
            "the resolved budgets are {limits:?}, not the generated defaults"
        ));
    }
    if limits.max_memory.unwrap_or(0) == 0 || limits.max_fuel.unwrap_or(0) == 0 {
        return Err("a generated default is zero: the calibration is not measured".to_owned());
    }
    let (upload, _) = grey_png(4, 4);
    disarm(&upload, &policy)
        .map(|_| ())
        .map_err(|r| format!("the default budgets refused a 4x4 PNG: {r}"))
}

#[test]
fn host_2_an_empty_slice_is_a_usage_error_with_exit_2_and_no_input_read() -> TestResult {
    let (upload, _) = grey_png(4, 4);
    let none: [Policy; 0] = [];
    let rejected = match disarm(&upload, &none) {
        Err(rejected) => rejected,
        Ok(_) => return Err("an empty list was disarmed".to_owned()),
    };
    if rejected.code() != Code::Usage || rejected.code().exit_status() != 2 {
        return Err(format!(
            "{} with exit {}",
            rejected.code(),
            rejected.code().exit_status()
        ));
    }
    if !rejected.render().starts_with("error[usage]: ") {
        return Err(rejected.render());
    }
    Ok(())
}
