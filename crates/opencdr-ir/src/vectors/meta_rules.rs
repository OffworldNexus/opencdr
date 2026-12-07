//! `Meta` frames: order, repeats, the declared count, the field mask (`images-ir.md` §4.6, `ir-proofs.md` §2.1) and the
//! numeric and calendar ranges of §4.6. The text predicate of §4.7 is in `text_rules.rs`. A bad frame is refused at its
//! own index (2 for the single-field streams below); an accepted twin is `Accept`.

use super::bytes::{
    EXTERNAL, Hdr, KEEP, P, PAGES, begin, end, frame_start, keep_all, layout, meta, rational,
    rows_of, text, text_meta,
};
use super::{Expect, Vector, text_rules, vector};

/// The stream of one `Meta` frame under a declared count of one: `Begin`, the header, the field frame (index 2), a
/// band and `End`.
fn one_meta_frames(field_frame: Vec<u8>) -> Vec<Vec<u8>> {
    vec![
        begin(),
        Hdr {
            metas: 1,
            ..Hdr::still(1, 1, 3)
        }
        .frame(),
        field_frame,
        frame_start(0),
        rows_of(1),
        end(),
    ]
}

/// The stream of one field frame under a declared count of one, with its expectation: `Accept`, or a refusal at 2.
pub(super) fn one_meta(name: String, params: P, field_frame: Vec<u8>, accepted: bool) -> Vector {
    let expect = if accepted {
        Expect::Accept
    } else {
        Expect::RefuseAtFrame(2)
    };
    vector(name, params, one_meta_frames(field_frame), expect)
}

/// A valid value (the bytes after the field id) of every metadata field, for streams that need one.
#[must_use]
pub fn valid_value(field: u16) -> Vec<u8> {
    match field {
        1 => text(b"Canon"),
        2 => text(b"EOS R5"),
        3 => text(b"RF24-70"),
        4 => text(b"Ada"),
        5 => text(b"(c) 2026"),
        6 => text(b"scan"),
        7 => [2026_u16.to_le_bytes().as_slice(), &[12, 6, 10, 0, 0]].concat(),
        8 => 60_i16.to_le_bytes().to_vec(),
        9 => rational(1, 250),
        10 => rational(14, 5),
        11 => 400_u32.to_le_bytes().to_vec(),
        12 => rational(50, 1),
        13 => gps(487_000_000, 20_000_000),
        _ => 35_000_i32.to_le_bytes().to_vec(),
    }
}

/// The metadata vectors: the order, the count and the mask rules, the text predicate, then the numeric rules.
#[must_use]
pub fn all() -> Vec<Vector> {
    let mut out = order_and_mask();
    out.extend(text_rules::all());
    out.extend(numeric_rules());
    out
}

/// `Begin`, a header declaring `metas` metadata frames, the given frames, a band and `End`.
fn with_metas(metas: u32, metadata: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    let mut frames = vec![
        begin(),
        Hdr {
            metas,
            ..Hdr::still(1, 1, 3)
        }
        .frame(),
    ];
    frames.extend(metadata);
    frames.push(frame_start(0));
    frames.push(rows_of(1));
    frames.push(end());
    frames
}

fn order_and_mask() -> Vec<Vector> {
    let camera = P {
        meta: 0b11,
        ..P::with_flags(KEEP | layout(3))
    };
    let gps_only = P {
        meta: (1 << 12) | (1 << 13),
        ..P::with_flags(KEEP | layout(3))
    };
    let bit_13_only = P {
        meta: 1 << 13,
        ..P::with_flags(KEEP | layout(3))
    };
    let external = P {
        meta: 1,
        ..P::with_flags(EXTERNAL | layout(3))
    };
    vec![
        vector(
            "wall_1_mask_camera_admits_make_and_model_is_accepted",
            camera,
            with_metas(2, vec![meta(1, &valid_value(1)), meta(2, &valid_value(2))]),
            Expect::Accept,
        ),
        vector(
            "wall_1_mask_camera_refuses_gps_position_at_frame_2",
            camera,
            one_meta_frames(meta(13, &valid_value(13))),
            Expect::RefuseAtFrame(2),
        ),
        vector(
            "wall_1_mask_camera_refuses_lens_model_at_frame_2",
            camera,
            one_meta_frames(meta(3, &valid_value(3))),
            Expect::RefuseAtFrame(2),
        ),
        vector(
            "wall_1_mask_camera_in_then_out_is_refused_at_frame_3",
            camera,
            with_metas(
                2,
                vec![meta(1, &valid_value(1)), meta(13, &valid_value(13))],
            ),
            Expect::RefuseAtFrame(3),
        ),
        vector(
            "wall_1_mask_gps_pair_admits_altitude_is_accepted",
            gps_only,
            one_meta_frames(meta(14, &valid_value(14))),
            Expect::Accept,
        ),
        vector(
            "wall_1_mask_bit_13_alone_refuses_gps_position_at_frame_2",
            bit_13_only,
            one_meta_frames(meta(13, &valid_value(13))),
            Expect::RefuseAtFrame(2),
        ),
        vector(
            "wall_1_mask_external_admits_a_masked_field_is_accepted",
            external,
            one_meta_frames(meta(1, &valid_value(1))),
            Expect::Accept,
        ),
        vector(
            "wall_1_meta_id_zero_is_refused_at_frame_2",
            keep_all(),
            one_meta_frames(text_meta(0, b"x")),
            Expect::RefuseAtFrame(2),
        ),
        vector(
            "wall_1_meta_id_fifteen_is_refused_at_frame_2",
            keep_all(),
            one_meta_frames(text_meta(15, b"x")),
            Expect::RefuseAtFrame(2),
        ),
        vector(
            "wall_1_meta_out_of_order_is_refused_at_frame_3",
            keep_all(),
            with_metas(2, vec![text_meta(3, b"Lens"), text_meta(1, b"Canon")]),
            Expect::RefuseAtFrame(3),
        ),
        vector(
            "wall_1_meta_in_ascending_order_is_accepted",
            keep_all(),
            with_metas(2, vec![text_meta(1, b"Canon"), text_meta(3, b"Lens")]),
            Expect::Accept,
        ),
        vector(
            "wall_1_repeated_meta_is_refused_at_frame_3",
            keep_all(),
            with_metas(2, vec![text_meta(1, b"Canon"), text_meta(1, b"Canon")]),
            Expect::RefuseAtFrame(3),
        ),
        vector(
            "wall_1_fewer_metas_than_declared_refuses_the_frame_start_at_frame_3",
            keep_all(),
            with_metas(2, vec![text_meta(1, b"Canon")]),
            Expect::RefuseAtFrame(3),
        ),
        vector(
            "wall_1_meta_after_frame_start_of_the_first_page_is_refused_at_frame_3",
            keep_all(),
            vec![
                begin(),
                Hdr::still(1, 1, 3).frame(),
                frame_start(0),
                text_meta(1, b"Canon"),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(3),
        ),
        vector(
            "wall_1_meta_after_a_later_header_is_refused_at_frame_5",
            P {
                meta: 0x3FFF,
                ..P::with_flags(KEEP | PAGES | layout(3))
            },
            vec![
                begin(),
                Hdr {
                    pages: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                Hdr::later(1, 1, 3).frame(),
                text_meta(1, b"Canon"),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(5),
        ),
        vector(
            "wall_1_metadata_declared_under_mode_none_is_refused_at_the_header",
            P::with_flags(layout(3)),
            with_metas(1, vec![text_meta(1, b"Canon")]),
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_mask_full_fourteen_bits_accepts_every_field_in_order",
            keep_all(),
            full_mask_stream(),
            Expect::Accept,
        ),
    ]
}

/// All fourteen fields in ascending order, each with a valid value, under the full mask.
fn full_mask_stream() -> Vec<Vec<u8>> {
    let metadata = (1..=14_u16)
        .map(|field| meta(field, &valid_value(field)))
        .collect();
    with_metas(14, metadata)
}

/// The value bytes of a GPS position: latitude then longitude, both `i32` in 1e-7 degrees.
fn gps(lat_e7: i32, lon_e7: i32) -> Vec<u8> {
    [lat_e7.to_le_bytes(), lon_e7.to_le_bytes()].concat()
}

/// The numeric and calendar rules of §4.6: one accepted and one refused value per rule.
fn numeric_rules() -> Vec<Vector> {
    let date = |year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8| {
        let mut value = year.to_le_bytes().to_vec();
        value.extend_from_slice(&[month, day, hour, minute, second]);
        value
    };
    let rows: Vec<(&str, u16, Vec<u8>, bool)> = vec![
        (
            "capture_time_2026_12_06",
            7,
            date(2026, 12, 6, 10, 0, 0),
            true,
        ),
        ("capture_time_year_zero", 7, date(0, 12, 6, 10, 0, 0), false),
        (
            "capture_time_month_13",
            7,
            date(2026, 13, 6, 10, 0, 0),
            false,
        ),
        (
            "capture_time_feb_29_in_2026",
            7,
            date(2026, 2, 29, 10, 0, 0),
            false,
        ),
        (
            "capture_time_feb_29_in_2024",
            7,
            date(2024, 2, 29, 10, 0, 0),
            true,
        ),
        (
            "capture_time_hour_24",
            7,
            date(2026, 12, 6, 24, 0, 0),
            false,
        ),
        (
            "capture_time_second_60",
            7,
            date(2026, 12, 6, 10, 0, 60),
            false,
        ),
        (
            "capture_time_31_april",
            7,
            date(2026, 4, 31, 10, 0, 0),
            false,
        ),
        (
            "capture_time_30_april",
            7,
            date(2026, 4, 30, 10, 0, 0),
            true,
        ),
        ("utc_offset_plus_60", 8, 60_i16.to_le_bytes().to_vec(), true),
        (
            "utc_offset_7_minutes",
            8,
            7_i16.to_le_bytes().to_vec(),
            false,
        ),
        ("utc_offset_840", 8, 840_i16.to_le_bytes().to_vec(), true),
        ("utc_offset_841", 8, 841_i16.to_le_bytes().to_vec(), false),
        (
            "utc_offset_minus_720",
            8,
            (-720_i16).to_le_bytes().to_vec(),
            true,
        ),
        (
            "utc_offset_minus_721",
            8,
            (-721_i16).to_le_bytes().to_vec(),
            false,
        ),
        ("exposure_1_over_250", 9, rational(1, 250), true),
        ("exposure_zero_numerator", 9, rational(0, 1), false),
        ("exposure_not_reduced", 9, rational(2, 4), false),
        ("f_number_14_over_5", 10, rational(14, 5), true),
        ("iso_400", 11, 400_u32.to_le_bytes().to_vec(), true),
        ("iso_zero", 11, 0_u32.to_le_bytes().to_vec(), false),
        (
            "iso_16777215",
            11,
            16_777_215_u32.to_le_bytes().to_vec(),
            true,
        ),
        (
            "iso_16777216",
            11,
            16_777_216_u32.to_le_bytes().to_vec(),
            false,
        ),
        ("focal_length_50", 12, rational(50, 1), true),
        ("gps_position_pole_edge", 13, gps(900_000_000, 0), true),
        ("gps_latitude_above_pole", 13, gps(900_000_001, 0), false),
        (
            "gps_longitude_below_range",
            13,
            gps(0, -1_800_000_001),
            false,
        ),
        (
            "gps_altitude_minus_1e9",
            14,
            (-1_000_000_000_i32).to_le_bytes().to_vec(),
            true,
        ),
        (
            "gps_altitude_above_1e9",
            14,
            1_000_000_001_i32.to_le_bytes().to_vec(),
            false,
        ),
    ];
    rows.into_iter()
        .map(|(rule, field, value, accepted)| {
            one_meta(
                format!("img_4_{rule}_{}", verdict_label(accepted)),
                keep_all(),
                meta(field, &value),
                accepted,
            )
        })
        .collect()
}

/// The name suffix of a vector's verdict.
pub(super) fn verdict_label(accepted: bool) -> &'static str {
    if accepted { "accepted" } else { "refused" }
}
