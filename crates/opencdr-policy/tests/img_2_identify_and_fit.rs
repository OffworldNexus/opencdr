//! IMG-2: constraints decide what comes out. A format outside the alternative's accepted set is
//! refused right after identification, before any decoder exists; a page over its box is fitted,
//! never enlarged, and says so; under `oversize = reject` it is refused and names the setting.

use opencdr_policy::{
    Code, Format, Kind, LimitValue, Oversize, PageCaps, Policy, fit_page, identify_refusal,
    pixel_count, row_for_id,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PNG: u64 = 1;
const JPEG: u64 = 2;
const HEIC: u64 = 7;

#[test]
fn img_2_format_outside_input_formats_is_refused_before_any_decoder() -> TestResult {
    let policy = Policy::builder()
        .kind(Kind::Image)
        .input_formats([Format::Png])
        .build()?;
    let refusal = identify_refusal(&policy, JPEG).ok_or("jpeg must be refused")?;
    assert_eq!(refusal.code(), Code::FormatNotAllowed);
    assert_eq!(refusal.key(), Some("input_formats"));
    assert_eq!(refusal.input_format(), Some("jpeg"));
    Ok(())
}

#[test]
fn img_2_recognised_unsupported_format_is_named_before_the_format_list() -> TestResult {
    let policy = Policy::builder()
        .kind(Kind::Image)
        .input_formats([Format::Png])
        .build()?;
    let refusal = identify_refusal(&policy, HEIC).ok_or("heic must be refused")?;
    assert_eq!(refusal.code(), Code::UnsupportedFormat);
    assert_eq!(refusal.input_format(), Some("heic"));
    assert!(row_for_id(HEIC).is_some_and(|row| row.decoder.is_none()));
    Ok(())
}

#[test]
fn img_2_unknown_or_out_of_table_ids_are_unknown_format() -> TestResult {
    let policy = Policy::builder().kind(Kind::Image).build()?;
    for id in [0, 999] {
        let refusal = identify_refusal(&policy, id).ok_or("an unknown id must be refused")?;
        assert_eq!(refusal.code(), Code::UnknownFormat);
        assert_eq!(refusal.input_format(), None);
    }
    Ok(())
}

#[test]
fn img_2_listed_decodable_format_may_run() -> TestResult {
    let policy = Policy::builder().kind(Kind::Image).build()?;
    assert_eq!(identify_refusal(&policy, PNG), None);
    Ok(())
}

#[test]
fn img_2_still_within_its_box_is_never_enlarged() -> TestResult {
    let policy = Policy::builder()
        .kind(Kind::Image)
        .max_dimensions(2_048, 2_048)
        .build()?;
    let fitted = fit_page(100, 50, policy.page_caps(), Oversize::Fit)
        .map_err(|rejection| rejection.render())?;
    assert_eq!(
        (fitted.width, fitted.height, fitted.fitted),
        (100, 50, false)
    );
    Ok(())
}

#[test]
fn img_2_oversized_photo_is_fitted_to_the_box_and_says_so() -> TestResult {
    let policy = Policy::builder()
        .kind(Kind::Image)
        .max_dimensions(2_048, 2_048)
        .build()?;
    let fitted = fit_page(4_000, 3_000, policy.page_caps(), Oversize::Fit)
        .map_err(|rejection| rejection.render())?;
    assert_eq!(
        (fitted.width, fitted.height, fitted.fitted),
        (2_048, 1_536, true)
    );
    Ok(())
}

#[test]
fn img_2_oversize_reject_refuses_and_names_the_setting() -> TestResult {
    let policy = Policy::builder()
        .kind(Kind::Image)
        .max_dimensions(2_048, 2_048)
        .oversize(Oversize::Reject)
        .build()?;
    let rejection = match fit_page(4_000, 3_000, policy.page_caps(), Oversize::Reject) {
        Err(rejection) => rejection,
        Ok(fitted) => return Err(format!("expected a refusal, got {fitted:?}").into()),
    };
    assert_eq!(rejection.code(), Code::DimensionsExceeded);
    assert_eq!(rejection.key(), Some("max_dimensions"));
    assert_eq!(
        rejection.limit(),
        Some(LimitValue::Dimensions {
            width: 2_048,
            height: 2_048
        })
    );
    assert_eq!(rejection.page(), Some((4_000, 3_000)));
    Ok(())
}

#[test]
fn img_2_pixel_cap_lowers_the_width_to_the_largest_that_fits() -> TestResult {
    let caps = PageCaps {
        max_width: 65_535,
        max_height: 65_535,
        max_pixels: 1_000_000,
    };
    let fitted = fit_page(4_000, 3_000, caps, Oversize::Fit).map_err(|r| r.render())?;
    let area = pixel_count(fitted.width, fitted.height);
    assert!(area <= 1_000_000, "area {area} is over the cap");
    assert!(fitted.fitted && fitted.width < 4_000);
    let next = fitted.width.checked_add(1).ok_or("width overflow")?;
    let next_height = u64::from(3_000_u32)
        .checked_mul(u64::from(next))
        .and_then(|product| product.checked_add(2_000))
        .and_then(|sum| sum.checked_div(4_000))
        .ok_or("height overflow")?;
    let wider_area = u64::from(next)
        .checked_mul(next_height)
        .ok_or("area overflow")?;
    assert!(
        wider_area > 1_000_000,
        "one more column still fits: not the largest"
    );
    Ok(())
}

#[test]
fn img_2_pixel_cap_below_one_column_is_refused() -> TestResult {
    let caps = PageCaps {
        max_width: 65_535,
        max_height: 65_535,
        max_pixels: 1,
    };
    let rejection = match fit_page(1, 4_000, caps, Oversize::Fit) {
        Err(rejection) => rejection,
        Ok(fitted) => return Err(format!("expected a refusal, got {fitted:?}").into()),
    };
    assert_eq!(rejection.code(), Code::PixelsExceeded);
    assert_eq!(rejection.key(), Some("max_pixels"));
    Ok(())
}

#[test]
fn img_2_full_u32_sides_have_exact_area_and_fit_without_overflow() -> TestResult {
    let zero_side = PageCaps {
        max_width: 1,
        max_height: 1,
        max_pixels: 1,
    };
    assert_eq!(
        fit_page(0, 1, zero_side, Oversize::Fit)
            .err()
            .map(|r| r.code()),
        Some(Code::MalformedInput)
    );
    assert_eq!(pixel_count(u32::MAX, u32::MAX), 18_446_744_065_119_617_025);
    let caps = PageCaps {
        max_width: 65_535,
        max_height: 65_535,
        max_pixels: u64::MAX,
    };
    let fitted = fit_page(u32::MAX, u32::MAX, caps, Oversize::Fit).map_err(|r| r.render())?;
    assert_eq!(
        (fitted.width, fitted.height, fitted.fitted),
        (65_535, 65_535, true)
    );
    Ok(())
}
