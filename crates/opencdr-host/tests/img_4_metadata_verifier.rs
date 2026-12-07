//! IMG-4 and WALL-1 through the real verifier module: for every boundary value of every allow-listed field (the caps,
//! the calendar, the offset, the rational and count ranges, the GPS and altitude ranges, and a set of texts from ASCII to
//! bidi controls, overlong and surrogate bytes, and 4 KiB), under every group mask and under mode `none`, the honest
//! decoder's output stream is ACCEPTED by the verifier. The verifier refuses a field outside the mask, a value outside
//! its rule and a text it does not accept, so acceptance proves all three at once: the decoder never writes an
//! out-of-mask field, never an invalid value, and under mode `none` never a `Meta` frame.

mod common;

use common::TestResult;
use common::exif::{Ifd, block};
use opencdr_policy::{MetaGroup, MetaGroups, MetadataMode};
use opencdr_testkit::exif::{Field, ascii, byte, long, rationals, short};

/// The UTF-8 bytes of `text`.
fn text(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

/// The text values every text field is tried with: ASCII, Latin, emoji, CJK, marks, controls, bidi, the caps and
/// the byte forms a UTF-8 decoder must refuse.
fn text_values(cap: usize) -> Vec<Vec<u8>> {
    vec![
        text("A"),
        text("Müller"),
        text("😀"),
        text("漢字"),
        text("e\u{0301}"),
        text("\u{202E}abc"),
        text("a\u{200E}b"),
        text("a\u{200D}b"),
        text("a\u{FE0F}"),
        text("\u{FFFD}"),
        text("Ca\0non"),
        text("\u{0000}"),
        vec![0xED, 0xA0, 0x80],
        vec![0xC0, 0x80],
        vec![b'x'; cap],
        vec![b'x'; cap.saturating_add(1)],
        vec![b'y'; 4096],
    ]
}

/// Every case the matrix holds: a name and the block that carries it.
fn cases() -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let text_fields: [(&str, u16, Ifd, usize); 6] = [
        ("make", 0x010F, Ifd::Zero, 64),
        ("model", 0x0110, Ifd::Zero, 64),
        ("lens", 0xA434, Ifd::Exif, 64),
        ("artist", 0x013B, Ifd::Zero, 256),
        ("copyright", 0x8298, Ifd::Zero, 256),
        ("description", 0x010E, Ifd::Zero, 1024),
    ];
    for (name, tag, ifd, cap) in text_fields {
        for (index, value) in text_values(cap).into_iter().enumerate() {
            out.push((
                format!("{name} text {index}"),
                block(ifd, vec![ascii(tag, &value)]),
            ));
        }
    }
    let dates = [
        "0001:01:01 00:00:00",
        "9999:12:31 23:59:59",
        "0000:01:01 00:00:00",
        "2023:02:29 00:00:00",
        "2024:02:29 12:00:00",
        "2024:13:01 00:00:00",
        "2024:01:01 24:00:00",
        "2024:01:01 23:59:60",
        "2024-01-01 00:00:00",
    ];
    for (index, date) in dates.iter().enumerate() {
        out.push((
            format!("capture time {index}"),
            block(Ifd::Exif, vec![ascii(0x9003, date.as_bytes())]),
        ));
    }
    let offsets = [
        "+14:00", "-12:00", "+14:01", "-12:01", "+05:45", "+00:07", "-00:00", "+99:59", "+00:00",
    ];
    for (index, offset) in offsets.iter().enumerate() {
        out.push((
            format!("utc offset {index}"),
            block(Ifd::Exif, vec![ascii(0x9011, offset.as_bytes())]),
        ));
    }
    let pairs = [
        (1, 250),
        (0, 1),
        (1, 0),
        (4, 8),
        (u32::MAX, 1),
        (1, u32::MAX),
        (0, 0),
        (28, 10),
    ];
    for (tag, name) in [
        (0x829A, "exposure"),
        (0x829D, "f-number"),
        (0x920A, "focal"),
    ] {
        for (index, (numerator, denominator)) in pairs.iter().enumerate() {
            out.push((
                format!("{name} {index}"),
                block(
                    Ifd::Exif,
                    vec![rationals(tag, &[(*numerator, *denominator)])],
                ),
            ));
        }
    }
    for (index, value) in [0_u32, 1, 16_777_215, 16_777_216, u32::MAX]
        .iter()
        .enumerate()
    {
        out.push((
            format!("iso long {index}"),
            block(Ifd::Exif, vec![long(0x8827, *value)]),
        ));
    }
    out.push((
        "iso short".to_owned(),
        block(Ifd::Exif, vec![short(0x8827, 400)]),
    ));
    let gps: [(&str, Vec<Field>); 8] = [
        (
            "gps edge in range",
            vec![
                ascii(0x0001, b"N"),
                rationals(0x0002, &[(90, 1), (0, 1), (0, 1)]),
                ascii(0x0003, b"E"),
                rationals(0x0004, &[(180, 1), (0, 1), (0, 1)]),
                byte(0x0005, 0),
                rationals(0x0006, &[(1_000_000, 1)]),
            ],
        ),
        (
            "gps latitude over",
            vec![
                ascii(0x0001, b"N"),
                rationals(0x0002, &[(90, 1), (0, 1), (1, 1)]),
                ascii(0x0003, b"E"),
                rationals(0x0004, &[(180, 1), (0, 1), (0, 1)]),
            ],
        ),
        (
            "gps south west",
            vec![
                ascii(0x0001, b"S"),
                rationals(0x0002, &[(89, 1), (59, 1), (59, 1)]),
                ascii(0x0003, b"W"),
                rationals(0x0004, &[(179, 1), (59, 1), (59, 1)]),
                byte(0x0005, 1),
                rationals(0x0006, &[(1_000_000, 1)]),
            ],
        ),
        (
            "gps bad reference",
            vec![
                ascii(0x0001, b"X"),
                rationals(0x0002, &[(10, 1), (0, 1), (0, 1)]),
                ascii(0x0003, b"E"),
                rationals(0x0004, &[(10, 1), (0, 1), (0, 1)]),
            ],
        ),
        (
            "gps longitude over",
            vec![
                ascii(0x0001, b"N"),
                rationals(0x0002, &[(10, 1), (0, 1), (0, 1)]),
                ascii(0x0003, b"W"),
                rationals(0x0004, &[(180, 1), (0, 1), (1, 1)]),
            ],
        ),
        (
            "gps zero denominator",
            vec![
                ascii(0x0001, b"N"),
                rationals(0x0002, &[(10, 0), (0, 1), (0, 1)]),
                ascii(0x0003, b"E"),
                rationals(0x0004, &[(10, 1), (0, 1), (0, 1)]),
            ],
        ),
        (
            "altitude over",
            vec![byte(0x0005, 0), rationals(0x0006, &[(1_000_001, 1)])],
        ),
        (
            "altitude below sea level at the limit",
            vec![byte(0x0005, 1), rationals(0x0006, &[(1_000_000, 1)])],
        ),
    ];
    for (name, fields) in gps {
        out.push((name.to_owned(), block(Ifd::Gps, fields)));
    }
    out
}

/// The group masks the matrix runs under: every group, and each group alone.
fn masks() -> Vec<(&'static str, MetaGroups)> {
    let groups = [
        MetaGroup::Camera,
        MetaGroup::Lens,
        MetaGroup::Author,
        MetaGroup::CaptureTime,
        MetaGroup::Exposure,
        MetaGroup::Gps,
    ];
    let mut out = vec![(
        "all groups",
        groups
            .into_iter()
            .fold(MetaGroups::default(), MetaGroups::with),
    )];
    for (name, group) in [
        ("camera", MetaGroup::Camera),
        ("lens", MetaGroup::Lens),
        ("author", MetaGroup::Author),
        ("capture-time", MetaGroup::CaptureTime),
        ("exposure", MetaGroup::Exposure),
        ("gps", MetaGroup::Gps),
    ] {
        out.push((name, MetaGroups::default().with(group)));
    }
    out
}

#[test]
fn img_4_every_boundary_value_under_every_mask_is_accepted_by_the_real_verifier() -> TestResult {
    let host = common::png::png_host_echo()?;
    let mut runs = 0_usize;
    let mut refused = Vec::new();
    let keep_policies: Vec<(&str, opencdr_policy::Policy)> = masks()
        .into_iter()
        .map(|(name, groups)| {
            let policy = common::builder(opencdr_policy::Kind::Image)
                .output_format(opencdr_policy::Format::Png)
                .output_format(opencdr_policy::Format::Png)
                .metadata(MetadataMode::Keep)
                .metadata_groups(groups.iter())
                .build()
                .map_err(|error| format!("{error:?}"))?;
            Ok((name, policy))
        })
        .collect::<Result<_, String>>()?;
    let mut policies = keep_policies;
    policies.push((
        "mode none",
        common::builder(opencdr_policy::Kind::Image)
            .output_format(opencdr_policy::Format::Png)
            .build()
            .map_err(|error| format!("{error:?}"))?,
    ));
    for (label, block) in cases() {
        let input = opencdr_testkit::pngs::build(
            (2, 2),
            (0, 8),
            false,
            &[1, 2, 3, 4],
            &[opencdr_testkit::pngs::chunk(b"eXIf", &block)],
        );
        for (mask, policy) in &policies {
            runs += 1;
            if let Err(rejected) = host.disarm(&input, policy) {
                refused.push(format!("{label} under {mask}: {:?}", rejected.code()));
            }
        }
    }
    if refused.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} of {runs} runs were refused by the verifier, first: {:?}",
            refused.len(),
            refused.iter().take(8).collect::<Vec<_>>()
        ))
    }
}
