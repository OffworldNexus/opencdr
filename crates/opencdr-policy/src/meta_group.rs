//! The metadata groups a policy keeps (IMG-4, design §4.6). A group is a plain-language bundle of
//! fields from the closed IR table. The policy names groups, and the fields a decoder may read and
//! keep are the union of theirs. Every field of the table belongs to exactly one group.
//!
//! The groups are applied by the decoder; the verifier does not yet enforce them (see issue #180).

use opencdr_ir::MetaField;

spelled_enum! {
    /// A group of metadata fields a policy may keep, spelled as in `metadata_groups`.
    ///
    /// The groups are applied by the decoder; the verifier does not yet enforce them (see issue
    /// #180).
    pub enum MetaGroup {
        /// The camera make and model.
        Camera = "camera",
        /// The lens model.
        Lens = "lens",
        /// The author, the copyright notice and the image description (caption).
        Author = "author",
        /// The capture date and time, and their offset from UTC.
        CaptureTime = "capture-time",
        /// The exposure time, f-number, ISO speed and focal length.
        Exposure = "exposure",
        /// The GPS position and altitude.
        Gps = "gps",
    }
}

impl MetaGroup {
    /// The group a field belongs to. Every field of the closed table has exactly one.
    #[must_use]
    pub const fn of(field: MetaField) -> Self {
        match field {
            MetaField::CameraMake | MetaField::CameraModel => Self::Camera,
            MetaField::LensModel => Self::Lens,
            MetaField::Artist | MetaField::Copyright | MetaField::Description => Self::Author,
            MetaField::CaptureTime | MetaField::CaptureUtcOffset => Self::CaptureTime,
            MetaField::ExposureTime
            | MetaField::FNumber
            | MetaField::Iso
            | MetaField::FocalLength => Self::Exposure,
            MetaField::GpsPosition | MetaField::GpsAltitudeMm => Self::Gps,
        }
    }

    /// The fields of this group, in ascending id order.
    #[must_use]
    pub const fn fields(self) -> &'static [MetaField] {
        match self {
            Self::Camera => &[MetaField::CameraMake, MetaField::CameraModel],
            Self::Lens => &[MetaField::LensModel],
            Self::Author => &[
                MetaField::Artist,
                MetaField::Copyright,
                MetaField::Description,
            ],
            Self::CaptureTime => &[MetaField::CaptureTime, MetaField::CaptureUtcOffset],
            Self::Exposure => &[
                MetaField::ExposureTime,
                MetaField::FNumber,
                MetaField::Iso,
                MetaField::FocalLength,
            ],
            Self::Gps => &[MetaField::GpsPosition, MetaField::GpsAltitudeMm],
        }
    }

    /// The bit of this group in a [`MetaGroups`] set.
    const fn bit(self) -> u8 {
        match self {
            Self::Camera => 1,
            Self::Lens => 2,
            Self::Author => 4,
            Self::CaptureTime => 8,
            Self::Exposure => 16,
            Self::Gps => 32,
        }
    }
}

/// A set of metadata groups: what one policy keeps. Iteration is in documentation order, so two
/// sets with the same groups are equal whatever order the developer listed them in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MetaGroups {
    bits: u8,
}

impl MetaGroups {
    /// No group: the default, and what `metadata = "none"` keeps.
    pub const NONE: Self = Self { bits: 0 };

    /// The set with `group` added.
    #[must_use]
    pub const fn with(self, group: MetaGroup) -> Self {
        Self {
            bits: self.bits | group.bit(),
        }
    }

    /// Whether the set holds `group`.
    #[must_use]
    pub const fn contains(self, group: MetaGroup) -> bool {
        (self.bits & group.bit()) != 0
    }

    /// Whether the set holds no group.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.bits == 0
    }

    /// The groups of the set, in documentation order.
    pub fn iter(self) -> impl Iterator<Item = MetaGroup> {
        MetaGroup::SPELLINGS
            .iter()
            .map(|entry| entry.1)
            .filter(move |group| self.contains(*group))
    }

    /// The fields the set allows, in ascending id order, each once.
    #[must_use]
    pub fn fields(self) -> Vec<MetaField> {
        let mut fields: Vec<MetaField> = self
            .iter()
            .flat_map(|group| group.fields().iter().copied())
            .collect();
        fields.sort_by_key(|field| field.code());
        fields
    }
}
