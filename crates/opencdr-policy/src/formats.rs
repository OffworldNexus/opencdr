//! Image formats (design §4.3, ADR-0001 decisions 7 and 8): the one `Format` type the docs use
//! (`Format::Tiff` names an input format or an output), the format table that the identify guest's
//! ids index, and the pure identification refusals that run before any decoder exists.
//!
//! The ids themselves are [`opencdr_core::FormatId`]: each exists once, in the core crate.

use opencdr_core::FormatId;

use crate::code::Code;
use crate::key;
use crate::kind::Kind;
use crate::policy::Policy;
use crate::rejected::Rejected;

spelled_enum! {
    /// A format this build decodes. Every output is one of these too, so `Format::Tiff` names
    /// both an input format and an output.
    pub enum Format {
        /// PNG, 8 or 16 bit, interlaced or not. Decoded and written.
        Png = "png",
        /// JPEG. Decoded only.
        Jpeg = "jpeg",
        /// GIF, animated or still. Decoded only.
        Gif = "gif",
        /// WebP, lossy, lossless or animated. Decoded and written.
        Webp = "webp",
        /// BMP. Decoded only.
        Bmp = "bmp",
        /// TIFF, every page. Decoded; written once its encoder passes the trust gate.
        Tiff = "tiff",
    }
}

impl Format {
    /// The formats this build writes as an output, in documentation order.
    pub const OUTPUTS: [Self; 4] = [Self::Webp, Self::Png, Self::Jpeg, Self::Tiff];

    /// The accepted output spellings, for usage errors.
    pub const OUTPUT_NAMES: &'static [&'static str] = &["webp", "png", "jpeg", "tiff"];

    /// Whether this build decodes the format for `kind`.
    #[must_use]
    pub fn decodes(self, kind: Kind) -> bool {
        FORMAT_TABLE
            .iter()
            .any(|row| row.decoder == Some(self) && row.kinds.contains(&kind))
    }
}

/// One row of the format table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatRow {
    /// The id the identify guest returns, from [`FormatId`]. Zero is never a row.
    pub id: u16,
    /// The name a rejection gives as `input_format`.
    pub name: &'static str,
    /// The decoder of this format, or `None` for a format recognised but not decoded.
    pub decoder: Option<Format>,
    /// The kinds this format can be read as.
    pub kinds: &'static [Kind],
}

const ALL_KINDS: &[Kind] = &[Kind::Image, Kind::Pages, Kind::Animation];
const STILL: &[Kind] = &[Kind::Image];

/// The table, in id order. Ids 1 to 19 are what the identify guest returns; `raw` (20) is reported
/// by the TIFF decoder's status 11 and no prefix rule names it. Every row without a decoder is a
/// refusal (`unsupported-format`) that needs no decoder and no model.
pub const FORMAT_TABLE: &[FormatRow] = &[
    FormatRow {
        id: FormatId::Png.code(),
        name: "png",
        decoder: Some(Format::Png),
        kinds: ALL_KINDS,
    },
    FormatRow {
        id: FormatId::Jpeg.code(),
        name: "jpeg",
        decoder: Some(Format::Jpeg),
        kinds: ALL_KINDS,
    },
    FormatRow {
        id: FormatId::Gif.code(),
        name: "gif",
        decoder: Some(Format::Gif),
        kinds: ALL_KINDS,
    },
    FormatRow {
        id: FormatId::Webp.code(),
        name: "webp",
        decoder: Some(Format::Webp),
        kinds: ALL_KINDS,
    },
    FormatRow {
        id: FormatId::Bmp.code(),
        name: "bmp",
        decoder: Some(Format::Bmp),
        kinds: ALL_KINDS,
    },
    FormatRow {
        id: FormatId::Tiff.code(),
        name: "tiff",
        decoder: Some(Format::Tiff),
        kinds: ALL_KINDS,
    },
    FormatRow {
        id: FormatId::Heic.code(),
        name: "heic",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::Heif.code(),
        name: "heif",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::Avif.code(),
        name: "avif",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::Jpeg2000.code(),
        name: "jpeg2000",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::Svg.code(),
        name: "svg",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::Cr2.code(),
        name: "cr2",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::Crw.code(),
        name: "crw",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::Cr3.code(),
        name: "cr3",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::Orf.code(),
        name: "orf",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::Rw2.code(),
        name: "rw2",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::Raf.code(),
        name: "raf",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::Mrw.code(),
        name: "mrw",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::X3f.code(),
        name: "x3f",
        decoder: None,
        kinds: STILL,
    },
    FormatRow {
        id: FormatId::Raw.code(),
        name: "raw",
        decoder: None,
        kinds: STILL,
    },
];

/// The row with identify id `id`, or `None` for zero or an id outside the table.
#[must_use]
pub fn row_for_id(id: u64) -> Option<&'static FormatRow> {
    FORMAT_TABLE.iter().find(|row| u64::from(row.id) == id)
}

/// The identification refusal of one alternative, for the id the identify guest returned. Checked
/// in this order, each before any decoder exists: `unknown-format` (zero or an id outside the
/// table), `unsupported-format` (a row without a decoder), `kind-not-allowed` (the kind is not one
/// the row reads as), `format-not-allowed` (the decoder's format is not in `input_formats`).
/// `None` means the decoder of the named format may run.
#[must_use]
pub fn identify_refusal(policy: &Policy, id: u64) -> Option<Rejected> {
    let Some(row) = row_for_id(id) else {
        return Some(Rejected::new(Code::UnknownFormat));
    };
    let Some(decoder) = row.decoder else {
        return Some(Rejected::new(Code::UnsupportedFormat).with_input_format(row.name));
    };
    if !row.kinds.contains(&policy.kind()) {
        return Some(
            Rejected::new(Code::KindNotAllowed)
                .with_key(key::KIND)
                .with_kind(policy.kind())
                .with_input_format(row.name),
        );
    }
    if !policy.accepts_format(decoder) {
        return Some(
            Rejected::new(Code::FormatNotAllowed)
                .with_key(key::INPUT_FORMATS)
                .with_input_format(row.name),
        );
    }
    None
}
