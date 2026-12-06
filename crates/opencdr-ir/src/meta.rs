//! The closed `MetaField` table and the typed values of a `Meta` frame (ADR-0002 §5, design §4.6).
//!
//! Numbers are read at their wire width and kept as written. Ranges, reduced rationals, the text
//! caps and the text predicate (Unicode, NFC, bidi) belong to the verifier, so a text value is its
//! raw bytes here. The table is mirrored by `metaFields` in `proofs/OpenCDR/IR/Spec.lean`: a change
//! to it is a new IR version by ADR, made in both places together.

use crate::constants::TAG_META;
use crate::error::IrError;
use crate::wire::{Reader, copy_bytes, expect_at_least, expect_body, push_bytes};

/// One field of the closed `MetaField` table. Wire ids 1 to 14 are final.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetaField {
    /// Id 1: camera manufacturer, text.
    CameraMake,
    /// Id 2: camera model, text.
    CameraModel,
    /// Id 3: lens model, text.
    LensModel,
    /// Id 4: author, text.
    Artist,
    /// Id 5: copyright notice, text.
    Copyright,
    /// Id 6: free description, text.
    Description,
    /// Id 7: capture date and time.
    CaptureTime,
    /// Id 8: offset of the capture time from UTC, in minutes.
    CaptureUtcOffset,
    /// Id 9: exposure time, a rational.
    ExposureTime,
    /// Id 10: f-number, a rational.
    FNumber,
    /// Id 11: ISO speed, a count.
    Iso,
    /// Id 12: focal length, a rational.
    FocalLength,
    /// Id 13: GPS position in 1e-7 degrees.
    GpsPosition,
    /// Id 14: GPS altitude in millimetres.
    GpsAltitudeMm,
}

/// The wire type of a metadata field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetaKind {
    /// UTF-8 text: `byte_len u16`, then the bytes. The cap and the text predicate are the verifier's.
    Text,
    /// `year u16`, then `month`, `day`, `hour`, `minute` and `second` as `u8`.
    DateTime,
    /// `i16` minutes from UTC.
    UtcOffset,
    /// `numerator u32`, then `denominator u32`.
    Rational,
    /// `u32`.
    Count,
    /// `lat_e7 i32`, then `lon_e7 i32`.
    Gps,
    /// `i32` millimetres.
    Altitude,
}

impl MetaField {
    /// The field id on the wire.
    #[must_use]
    pub const fn code(self) -> u16 {
        match self {
            Self::CameraMake => 1,
            Self::CameraModel => 2,
            Self::LensModel => 3,
            Self::Artist => 4,
            Self::Copyright => 5,
            Self::Description => 6,
            Self::CaptureTime => 7,
            Self::CaptureUtcOffset => 8,
            Self::ExposureTime => 9,
            Self::FNumber => 10,
            Self::Iso => 11,
            Self::FocalLength => 12,
            Self::GpsPosition => 13,
            Self::GpsAltitudeMm => 14,
        }
    }

    /// Reads a field id. Any id outside the table is `UnknownMetaField`.
    pub const fn from_code(code: u16) -> Result<Self, IrError> {
        Ok(match code {
            1 => Self::CameraMake,
            2 => Self::CameraModel,
            3 => Self::LensModel,
            4 => Self::Artist,
            5 => Self::Copyright,
            6 => Self::Description,
            7 => Self::CaptureTime,
            8 => Self::CaptureUtcOffset,
            9 => Self::ExposureTime,
            10 => Self::FNumber,
            11 => Self::Iso,
            12 => Self::FocalLength,
            13 => Self::GpsPosition,
            14 => Self::GpsAltitudeMm,
            _ => return Err(IrError::UnknownMetaField),
        })
    }

    /// The wire type of this field.
    #[must_use]
    pub const fn kind(self) -> MetaKind {
        match self {
            Self::CameraMake
            | Self::CameraModel
            | Self::LensModel
            | Self::Artist
            | Self::Copyright
            | Self::Description => MetaKind::Text,
            Self::CaptureTime => MetaKind::DateTime,
            Self::CaptureUtcOffset => MetaKind::UtcOffset,
            Self::ExposureTime | Self::FNumber | Self::FocalLength => MetaKind::Rational,
            Self::Iso => MetaKind::Count,
            Self::GpsPosition => MetaKind::Gps,
            Self::GpsAltitudeMm => MetaKind::Altitude,
        }
    }
}

/// The value of one metadata field, typed by its wire layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaValue {
    /// Text bytes, as written. The text predicate is the verifier's.
    Text(Vec<u8>),
    /// A local date and time, as written.
    DateTime {
        /// Year.
        year: u16,
        /// Month of the year.
        month: u8,
        /// Day of the month.
        day: u8,
        /// Hour of the day.
        hour: u8,
        /// Minute of the hour.
        minute: u8,
        /// Second of the minute.
        second: u8,
    },
    /// Offset from UTC in minutes.
    UtcOffset(i16),
    /// A rational number, as written.
    Rational {
        /// The numerator.
        numerator: u32,
        /// The denominator.
        denominator: u32,
    },
    /// A count.
    Count(u32),
    /// A GPS position in 1e-7 degrees. Wire order: latitude, then longitude.
    Gps {
        /// Latitude.
        lat_e7: i32,
        /// Longitude.
        lon_e7: i32,
    },
    /// An altitude in millimetres.
    Altitude(i32),
}

impl MetaValue {
    fn fits(&self, kind: MetaKind) -> bool {
        matches!(
            (self, kind),
            (Self::Text(_), MetaKind::Text)
                | (Self::DateTime { .. }, MetaKind::DateTime)
                | (Self::UtcOffset(_), MetaKind::UtcOffset)
                | (Self::Rational { .. }, MetaKind::Rational)
                | (Self::Count(_), MetaKind::Count)
                | (Self::Gps { .. }, MetaKind::Gps)
                | (Self::Altitude(_), MetaKind::Altitude)
        )
    }
}

/// One metadata entry: a field and a value of that field's type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaEntry {
    field: MetaField,
    value: MetaValue,
}

impl MetaEntry {
    /// Pairs a field with a value of its type. A value of another type is `MetaKindMismatch`.
    pub fn new(field: MetaField, value: MetaValue) -> Result<Self, IrError> {
        if value.fits(field.kind()) {
            Ok(Self { field, value })
        } else {
            Err(IrError::MetaKindMismatch)
        }
    }

    /// The field.
    #[must_use]
    pub const fn field(&self) -> MetaField {
        self.field
    }

    /// The value.
    #[must_use]
    pub const fn value(&self) -> &MetaValue {
        &self.value
    }

    /// Reads a `Meta` body: the field id, then the value of its type. A fixed-width value must fill
    /// its body exactly; a text value takes every byte after its length.
    pub(crate) fn decode(body: &[u8]) -> Result<Self, IrError> {
        expect_at_least(TAG_META, body, 4)?;
        let mut reader = Reader::new(body);
        let field = MetaField::from_code(reader.u16()?)?;
        let value = match field.kind() {
            MetaKind::Text => decode_text(&mut reader)?,
            MetaKind::DateTime => {
                expect_body(TAG_META, body, 9)?;
                MetaValue::DateTime {
                    year: reader.u16()?,
                    month: reader.u8()?,
                    day: reader.u8()?,
                    hour: reader.u8()?,
                    minute: reader.u8()?,
                    second: reader.u8()?,
                }
            }
            MetaKind::UtcOffset => {
                expect_body(TAG_META, body, 4)?;
                MetaValue::UtcOffset(reader.i16()?)
            }
            MetaKind::Rational => {
                expect_body(TAG_META, body, 10)?;
                MetaValue::Rational {
                    numerator: reader.u32()?,
                    denominator: reader.u32()?,
                }
            }
            MetaKind::Count => {
                expect_body(TAG_META, body, 6)?;
                MetaValue::Count(reader.u32()?)
            }
            MetaKind::Gps => {
                expect_body(TAG_META, body, 10)?;
                MetaValue::Gps {
                    lat_e7: reader.i32()?,
                    lon_e7: reader.i32()?,
                }
            }
            MetaKind::Altitude => {
                expect_body(TAG_META, body, 6)?;
                MetaValue::Altitude(reader.i32()?)
            }
        };
        Ok(Self { field, value })
    }

    /// Appends the body of a `Meta` frame: the field id, then the value.
    pub(crate) fn encode_body(&self, out: &mut Vec<u8>) -> Result<(), IrError> {
        push_bytes(out, &self.field.code().to_le_bytes())?;
        match &self.value {
            MetaValue::Text(bytes) => {
                let len = u16::try_from(bytes.len()).map_err(|_| IrError::TooLarge)?;
                push_bytes(out, &len.to_le_bytes())?;
                push_bytes(out, bytes)
            }
            MetaValue::DateTime {
                year,
                month,
                day,
                hour,
                minute,
                second,
            } => {
                push_bytes(out, &year.to_le_bytes())?;
                push_bytes(out, &[*month, *day, *hour, *minute, *second])
            }
            MetaValue::UtcOffset(minutes) => push_bytes(out, &minutes.to_le_bytes()),
            MetaValue::Rational {
                numerator,
                denominator,
            } => {
                push_bytes(out, &numerator.to_le_bytes())?;
                push_bytes(out, &denominator.to_le_bytes())
            }
            MetaValue::Count(count) => push_bytes(out, &count.to_le_bytes()),
            MetaValue::Gps { lat_e7, lon_e7 } => {
                push_bytes(out, &lat_e7.to_le_bytes())?;
                push_bytes(out, &lon_e7.to_le_bytes())
            }
            MetaValue::Altitude(mm) => push_bytes(out, &mm.to_le_bytes()),
        }
    }
}

fn decode_text(reader: &mut Reader<'_>) -> Result<MetaValue, IrError> {
    let declared = reader.u16()?;
    if usize::from(declared) != reader.remaining() {
        return Err(IrError::TextLength);
    }
    let remaining = reader.remaining();
    Ok(MetaValue::Text(copy_bytes(reader.take(remaining)?)?))
}
