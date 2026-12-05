//! IMG-10: no path yields verifier parameters for a kind its output cannot hold. The refusal is the
//! policy-only `output-not-available`, and it names the targets that can hold the request. In a list,
//! a refused alternative does not stop a valid one.

use opencdr_policy::{Alternatives, Code, Format, Kind, Policy};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn img_10_animation_with_tiff_names_the_targets_that_can_hold_it() -> TestResult {
    let refusal = Policy::builder()
        .kind(Kind::Animation)
        .output_format(Format::Tiff)
        .build()?
        .attempt_params()
        .err()
        .ok_or("animation with tiff must not yield parameters")?;
    assert_eq!(refusal.code(), Code::OutputNotAvailable);
    assert_eq!(refusal.key(), Some("output_format"));
    assert_eq!(refusal.allowed(), &[Format::Webp, Format::Png]);
    Ok(())
}

#[test]
fn img_10_a_list_yields_params_for_its_valid_alternative_only() -> TestResult {
    let list = Alternatives::new(vec![
        Policy::builder()
            .kind(Kind::Pages)
            .output_format(Format::Webp)
            .name("scan")
            .build()?,
        Policy::builder()
            .kind(Kind::Image)
            .output_format(Format::Png)
            .name("photo")
            .build()?,
    ])?;
    let slice = list.as_slice();
    let scan = slice.first().ok_or("the scan alternative")?;
    let photo = slice.get(1).ok_or("the photo alternative")?;
    assert_eq!(
        scan.attempt_params().err().map(|refusal| refusal.code()),
        Some(Code::OutputNotAvailable)
    );
    let params = photo.attempt_params()?;
    assert_eq!(params.verifier().max_width(), 65_535);
    assert!(params.verifier().flags().alpha_optional(), "auto channels");
    Ok(())
}
