//! IMG-5: the permissions of an attempt come from its kind alone. An animation permits animation and
//! nothing else; a still permits neither; a paged document is refused in this build because no
//! output that holds pages is enabled yet (TIFF waits for its trust gate, ADR-0002 decision 7).

use opencdr_policy::{Channels, Format, Kind, MetaMode, Policy};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn img_5_an_animation_permits_animation_and_no_pages() -> TestResult {
    let animated = Policy::builder()
        .kind(Kind::Animation)
        .output_format(Format::Png)
        .channels(Channels::Rgb)
        .build()?
        .attempt_params()?;
    let flags = animated.verifier().flags();
    assert!(flags.animation());
    assert!(!flags.pages());
    assert_eq!(
        flags.to_u16() & 0x00FF,
        0b0000_0001,
        "animation is bit 0 alone"
    );
    assert_eq!(flags.metadata(), MetaMode::None);
    Ok(())
}

#[test]
fn img_5_a_still_permits_neither_animation_nor_pages() -> TestResult {
    let still = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .channels(Channels::Rgb)
        .build()?
        .attempt_params()?;
    let flags = still.verifier().flags();
    assert!(!flags.animation());
    assert!(!flags.pages());
    assert_eq!(flags.to_u16() & 0x00FF, 0);
    Ok(())
}

#[test]
fn img_5_pages_stay_refused_until_an_output_that_holds_pages_is_enabled() -> TestResult {
    for output in [Format::Webp, Format::Png, Format::Tiff] {
        let refusal = Policy::builder()
            .kind(Kind::Pages)
            .output_format(output)
            .build()?
            .attempt_params()
            .err()
            .ok_or("no pages policy may yield parameters in this build")?;
        assert_eq!(refusal.code().as_str(), "output-not-available");
        assert_eq!(refusal.key(), Some("output_format"));
        assert!(
            refusal.allowed().is_empty(),
            "no enabled output holds pages yet"
        );
    }
    Ok(())
}
