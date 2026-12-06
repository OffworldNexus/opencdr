//! IMG-4: metadata is opt-in and minimal. A policy chooses which groups of the closed field table it
//! keeps: nothing by default, `keep` and `external` need a group list, a group list needs a mode
//! that keeps something, every field is in exactly one group, and the typed builder and the text
//! path end in the same policy. The chosen groups reach the reader as its field mask.

use opencdr_ir::MetaField;
use opencdr_metadata::read_exif;
use opencdr_policy::{Kind, MetaGroup, MetadataMode, Policy, UsageError, UsageReason, key};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The fields of each group, written out: the pinned mapping of the IMG-4 table.
const GROUP_FIELDS: [(&str, MetaGroup, &[MetaField]); 6] = [
    (
        "camera",
        MetaGroup::Camera,
        &[MetaField::CameraMake, MetaField::CameraModel],
    ),
    ("lens", MetaGroup::Lens, &[MetaField::LensModel]),
    (
        "author",
        MetaGroup::Author,
        &[
            MetaField::Artist,
            MetaField::Copyright,
            MetaField::Description,
        ],
    ),
    (
        "capture-time",
        MetaGroup::CaptureTime,
        &[MetaField::CaptureTime, MetaField::CaptureUtcOffset],
    ),
    (
        "exposure",
        MetaGroup::Exposure,
        &[
            MetaField::ExposureTime,
            MetaField::FNumber,
            MetaField::Iso,
            MetaField::FocalLength,
        ],
    ),
    (
        "gps",
        MetaGroup::Gps,
        &[MetaField::GpsPosition, MetaField::GpsAltitudeMm],
    ),
];

/// A little-endian TIFF block: IFD0 at offset 8 with Make "Canon" and Model "EOS R5".
const TIFF_BLOCK: &[u8] = b"II\x2A\x00\x08\x00\x00\x00\
    \x02\x00\
    \x0F\x01\x02\x00\x06\x00\x00\x00\x26\x00\x00\x00\
    \x10\x01\x02\x00\x07\x00\x00\x00\x2C\x00\x00\x00\
    \x00\x00\x00\x00\
    Canon\x00EOS R5\x00";

/// An image policy built from text, with the given keys after `kind = image`.
fn from_text(extra: &[(&str, &str)]) -> Result<Policy, UsageError> {
    let pairs: Vec<(&str, &str)> = std::iter::once(("kind", "image"))
        .chain(extra.iter().copied())
        .collect();
    Policy::from_pairs(pairs)
}

#[test]
fn img_4_by_default_no_metadata_field_is_kept() -> TestResult {
    let policy = Policy::builder().kind(Kind::Image).build()?;
    assert!(policy.metadata_groups().is_empty());
    assert!(policy.meta_fields().is_empty());
    Ok(())
}

#[test]
fn img_4_each_group_allows_exactly_its_literal_fields() -> TestResult {
    for (name, group, fields) in GROUP_FIELDS {
        let policy = from_text(&[("metadata", "keep"), ("metadata_groups", name)])?;
        let mask: Vec<MetaField> = policy.meta_fields().iter().collect();
        assert_eq!(mask, fields.to_vec(), "{name}");
        assert_eq!(
            policy.metadata_groups().iter().collect::<Vec<_>>(),
            vec![group],
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn img_4_every_field_of_the_table_is_in_exactly_one_group() -> TestResult {
    let mut listed: Vec<u16> = GROUP_FIELDS
        .iter()
        .flat_map(|(_, _, fields)| fields.iter().map(|field| field.code()))
        .collect();
    listed.sort_unstable();
    assert_eq!(listed, (1_u16..=14).collect::<Vec<u16>>());
    for (_, group, fields) in GROUP_FIELDS {
        assert_eq!(group.fields(), fields, "{group:?} holds its fields");
    }
    Ok(())
}

#[test]
fn img_4_keep_or_external_without_a_group_list_is_a_usage_error() -> TestResult {
    let typed_keep = Policy::builder()
        .kind(Kind::Image)
        .metadata(MetadataMode::Keep)
        .build()
        .err();
    let typed_external = Policy::builder()
        .kind(Kind::Image)
        .metadata(MetadataMode::External)
        .build()
        .err();
    let text_keep = from_text(&[("metadata", "keep")]).err();
    let text_external = from_text(&[("metadata", "external")]).err();
    for result in [typed_keep, typed_external, text_keep, text_external] {
        let error = result.ok_or("no usage error")?;
        assert_eq!(error.reason(), UsageReason::GroupsRequired);
        assert_eq!(error.key(), Some(key::METADATA_GROUPS));
        assert_eq!(error.valid(), MetaGroup::NAMES);
        assert!(
            error
                .to_string()
                .contains("metadata keep and external need metadata_groups"),
            "{error}"
        );
    }
    Ok(())
}

#[test]
fn img_4_a_group_list_without_a_keeping_mode_is_a_usage_error() -> TestResult {
    let text = from_text(&[("metadata", "none"), ("metadata_groups", "camera")]).err();
    let typed = Policy::builder()
        .kind(Kind::Image)
        .metadata(MetadataMode::None)
        .metadata_groups([MetaGroup::Camera])
        .build()
        .err();
    for result in [text, typed] {
        let error = result.ok_or("no usage error")?;
        assert_eq!(error.reason(), UsageReason::GroupsWithoutKeep);
        assert_eq!(error.key(), Some(key::METADATA_GROUPS));
    }
    Ok(())
}

#[test]
fn img_4_an_unknown_group_is_named_with_the_six_choices() -> TestResult {
    let error = from_text(&[("metadata", "keep"), ("metadata_groups", "camera,zoom")])
        .err()
        .ok_or("no usage error")?;
    assert_eq!(error.reason(), UsageReason::UnknownValue);
    assert_eq!(error.key(), Some(key::METADATA_GROUPS));
    assert_eq!(error.echoed(), Some("zoom"));
    assert_eq!(
        error.valid(),
        &[
            "camera",
            "lens",
            "author",
            "capture-time",
            "exposure",
            "gps"
        ]
    );
    Ok(())
}

#[test]
fn img_4_an_empty_segment_is_named_without_echoing_it() -> TestResult {
    let error = from_text(&[("metadata", "keep"), ("metadata_groups", "camera,,gps")])
        .err()
        .ok_or("no usage error")?;
    assert_eq!(error.reason(), UsageReason::UnknownValue);
    assert_eq!(error.echoed(), None);
    assert!(
        error.to_string().contains("an empty name between commas"),
        "{error}"
    );
    Ok(())
}

#[test]
fn img_4_a_repeated_group_is_named_and_refused_on_both_surfaces() -> TestResult {
    let text = from_text(&[
        ("metadata", "keep"),
        ("metadata_groups", "camera,gps,camera"),
    ])
    .err();
    let typed = Policy::builder()
        .kind(Kind::Image)
        .metadata(MetadataMode::Keep)
        .metadata_groups([MetaGroup::Camera, MetaGroup::Gps, MetaGroup::Camera])
        .build()
        .err();
    for result in [text, typed] {
        let error = result.ok_or("no usage error")?;
        assert_eq!(error.reason(), UsageReason::RepeatedGroup);
        assert!(
            error
                .to_string()
                .contains("camera is listed twice: list each group once"),
            "{error}"
        );
    }
    Ok(())
}

#[test]
fn img_4_an_empty_group_list_is_refused_on_both_surfaces() -> TestResult {
    let text = from_text(&[("metadata", "keep"), ("metadata_groups", "  ")]).err();
    let typed = Policy::builder()
        .kind(Kind::Image)
        .metadata(MetadataMode::Keep)
        .metadata_groups(Vec::<MetaGroup>::new())
        .build()
        .err();
    for result in [text, typed] {
        let error = result.ok_or("no usage error")?;
        assert_eq!(error.reason(), UsageReason::EmptyMetadataGroups);
    }
    Ok(())
}

#[test]
fn img_4_the_typed_builder_and_the_text_path_give_the_same_policy() -> TestResult {
    let typed = Policy::builder()
        .kind(Kind::Image)
        .metadata(MetadataMode::Keep)
        .metadata_groups([MetaGroup::Gps, MetaGroup::Camera])
        .build()?;
    let text = from_text(&[("metadata", "keep"), ("metadata_groups", "gps,camera")])?;
    assert_eq!(typed, text);
    assert_eq!(
        typed.meta_fields().iter().collect::<Vec<_>>(),
        vec![
            MetaField::CameraMake,
            MetaField::CameraModel,
            MetaField::GpsPosition,
            MetaField::GpsAltitudeMm,
        ]
    );
    // The mask is the union of the groups' bits: camera is fields 1 and 2, gps is fields 13 and 14.
    assert_eq!(typed.meta_fields().to_wire(), 0x3003);
    Ok(())
}

#[test]
fn img_4_the_chosen_groups_are_the_mask_the_reader_honours() -> TestResult {
    let camera = from_text(&[("metadata", "keep"), ("metadata_groups", "camera")])?;
    assert_eq!(camera.meta_fields().to_wire(), 0x0003);
    let kept = read_exif(TIFF_BLOCK, camera.meta_fields())?;
    let fields: Vec<MetaField> = kept.iter().map(|entry| entry.field()).collect();
    assert_eq!(fields, vec![MetaField::CameraMake, MetaField::CameraModel]);
    let lens = from_text(&[("metadata", "keep"), ("metadata_groups", "lens")])?;
    assert!(read_exif(TIFF_BLOCK, lens.meta_fields())?.is_empty());
    Ok(())
}
