//! DX-2: a rejection teaches. Every code has a stable string and an exit status; every rejection
//! says what happened (naming the format, kind or page involved), why (the limit with its unit and
//! the page that exceeded it), and the concrete change; and no rendered text repeats a value or a
//! byte that the caller or the file supplied.

use opencdr_policy::{
    Code, DecodeOutcome, Format, Kind, LimitValue, Oversize, PageCaps, Permits, Policy, Rejected,
    Source, decoder_outcome, fit_page, identify_refusal, pixel_count,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A value a hostile caller or file could carry: a bidi override, a control byte and a marker.
const HOSTILE: &str = "HOSTILE\u{202E}\u{0007}MARKER-7f3a";

#[test]
fn dx_2_every_code_has_a_distinct_stable_string_and_the_exit_status_of_the_charter() {
    let strings: Vec<&str> = Code::ALL.iter().map(|code| code.as_str()).collect();
    for (index, string) in strings.iter().enumerate() {
        assert!(!string.is_empty());
        let repeated = strings.iter().take(index).any(|earlier| earlier == string);
        assert!(!repeated, "{string} is listed twice");
    }
    for code in Code::ALL {
        let expected = if code == Code::InternalError { 4 } else { 3 };
        assert_eq!(code.exit_status(), expected, "{code:?}");
    }
}

#[test]
fn dx_2_every_rejection_says_what_and_what_to_change_once() {
    for code in Code::ALL {
        let rejected = Rejected::new(code);
        assert!(!rejected.what().is_empty(), "{code:?} has no what");
        assert!(!rejected.change().is_empty(), "{code:?} has no change");
        let rendered = rejected.render();
        assert!(rendered.starts_with(&format!("error[{}]", code.as_str())));
        if code != Code::NoAlternativeAccepted {
            assert!(rendered.contains("change:"), "{code:?}");
            assert_eq!(
                rendered.matches(&rejected.what()).count(),
                1,
                "{code:?} repeats its sentence: {rendered}"
            );
        }
    }
}

#[test]
fn dx_2_a_keyed_limit_names_its_unit_and_the_change_is_the_flag() {
    let rejected = Rejected::new(Code::MemoryExceeded)
        .with_key("max_memory")
        .with_limit(LimitValue::Bytes(268_435_456));
    assert_eq!(rejected.why().as_deref(), Some("max_memory is 256 MiB"));
    assert_eq!(rejected.change(), "a larger --max-memory");
}

#[test]
fn dx_2_a_page_over_its_box_names_the_box_and_the_page() -> TestResult {
    let rejected = match fit_page(
        4_000,
        3_000,
        PageCaps {
            max_width: 2_048,
            max_height: 2_048,
            max_pixels: pixel_count(2_048, 2_048),
        },
        Oversize::Reject,
    ) {
        Err(rejected) => rejected,
        Ok(fitted) => return Err(format!("expected a refusal, got {fitted:?}").into()),
    };
    assert_eq!(
        rejected.why().as_deref(),
        Some("max_dimensions is 2048x2048; the page is 4000x3000")
    );
    assert_eq!(
        rejected.change(),
        "--oversize fit, or a larger --max-dimensions"
    );
    Ok(())
}

#[test]
fn dx_2_output_not_available_lists_concrete_changes_and_says_none_when_there_are_none() {
    let with_targets = Rejected::new(Code::OutputNotAvailable)
        .with_key("bit_depth")
        .with_allowed(vec![Format::Png]);
    assert_eq!(
        with_targets.change(),
        "--bit-depth 8, or --output-format png"
    );
    let outputs = Rejected::new(Code::OutputNotAvailable)
        .with_key("output_format")
        .with_allowed(vec![Format::Webp, Format::Png]);
    assert_eq!(
        outputs.change(),
        "--output-format webp, or --output-format png"
    );
    let without = Rejected::new(Code::OutputNotAvailable)
        .with_key("output_format")
        .with_output(Format::Tiff);
    assert_eq!(
        without.what(),
        "output_format tiff is not available in this release"
    );
    assert_eq!(without.change(), "none in this release");
}

#[test]
fn dx_2_pages_not_allowed_reads_like_the_policy_page() -> TestResult {
    let DecodeOutcome::Refused(rejected) =
        decoder_outcome(7, Source::Other, Permits::for_kind(Kind::Image))
    else {
        return Err("status 7 must refuse".into());
    };
    assert_eq!(
        rejected.render(),
        "error[pages-not-allowed]: the input has several pages, kind = image\n  change: --kind pages, with a multi-page output (TIFF, once it ships)"
    );
    Ok(())
}

#[test]
fn dx_2_heic_names_the_format_and_the_change_on_one_line_each() -> TestResult {
    let policy = Policy::builder().kind(Kind::Image).build()?;
    let rejected = identify_refusal(&policy, 7).ok_or("heic must be refused")?;
    assert_eq!(
        rejected.render(),
        "error[unsupported-format]: the input is heic, which OpenCDR recognises but does not decode\n  change: send a JPEG or PNG copy; no OpenCDR setting changes this"
    );
    assert!(Format::NAMES.contains(&"png"));
    Ok(())
}

#[test]
fn dx_2_a_format_refusal_names_the_format_and_the_change_and_never_its_bytes() -> TestResult {
    let policy = Policy::builder()
        .kind(Kind::Image)
        .input_formats([Format::Png])
        .build()?;
    let rejected = identify_refusal(&policy, 2).ok_or("jpeg must be refused")?;
    let rendered = rejected.render();
    assert!(rendered.starts_with(
        "error[format-not-allowed]: the input is jpeg, which input_formats does not list"
    ));
    assert!(rendered.contains("change: add jpeg to input_formats: --input-formats <list>,jpeg"));
    assert!(!rendered.contains(HOSTILE));
    Ok(())
}

#[test]
fn dx_2_no_rendered_text_echoes_a_value_the_caller_or_file_supplied() -> TestResult {
    let unknown_value = Policy::from_pairs([("kind", "image"), ("channels", HOSTILE)])
        .err()
        .ok_or("a hostile channel must be a usage error")?;
    assert!(!unknown_value.to_string().contains(HOSTILE));
    assert_eq!(unknown_value.echoed(), None);
    let unknown_key = Policy::from_pairs([("kind", "image"), (HOSTILE, "1")])
        .err()
        .ok_or("a hostile key must be a usage error")?;
    assert!(!unknown_key.to_string().contains(HOSTILE));
    let bad_size = Policy::from_pairs([("kind", "image"), ("max_pixels", HOSTILE)])
        .err()
        .ok_or("a hostile size must be a usage error")?;
    assert!(!bad_size.to_string().contains(HOSTILE));
    let unknown_id = identify_refusal(&Policy::builder().kind(Kind::Image).build()?, 0)
        .ok_or("id 0 must be refused")?;
    assert!(!unknown_id.render().contains(HOSTILE));
    let oversize = fit_page(
        4_000,
        3_000,
        PageCaps {
            max_width: 2_048,
            max_height: 2_048,
            max_pixels: pixel_count(2_048, 2_048),
        },
        Oversize::Reject,
    )
    .err()
    .ok_or("an oversize page must be refused")?;
    assert!(!oversize.render().contains(HOSTILE));
    Ok(())
}

#[test]
fn dx_2_an_echo_is_short_printable_ascii_only() -> TestResult {
    let long = "x".repeat(41);
    let error = Policy::from_pairs([("kind", "image"), ("channels", long.as_str())])
        .err()
        .ok_or("a long channel must be a usage error")?;
    assert_eq!(error.echoed(), None);
    let printable = Policy::from_pairs([("kind", "image"), ("channels", "cmyk")])
        .err()
        .ok_or("cmyk must be a usage error")?;
    assert_eq!(printable.echoed(), Some("cmyk"));
    Ok(())
}
