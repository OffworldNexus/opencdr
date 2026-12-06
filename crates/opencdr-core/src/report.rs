//! The colour report word of a successful decoder (ADR-0002 decision 3, design §4.2): one `i32` that says what
//! the decoder did to the colours, so the report never travels through guest memory or the IR.
//!
//! Layout, bit by bit:
//!
//! | Bits | Field | Values |
//! |---|---|---|
//! | 0–7 | base | `0` done, `9` done with the background applied (any other value is not a success) |
//! | 8–15 | `source` | [`SourceColour`]: `0` none (read as sRGB), `1` sRGB, `2` Display P3, `3` Adobe RGB (1998), `4` Rec.2020, `5` Rec.2100 PQ, `6` Rec.2100 HLG, `255` the pages differ |
//! | 16–19 | `mapping` | [`Mapping`]: `0` none, `1` BT.2408, `2` Reinhard, `3` clip |
//! | 20–23 | `gamut` | [`Gamut`]: `0` none, `1` desaturate |
//! | 24 | `fitted` | `1` when a page was fitted to its box |
//! | 25–28 | `dropped` | `0` to `14`: the metadata fields the decoder read and did not emit (`15` is unassigned) |
//! | 29–31 | reserved | zero, the sign bit included |
//!
//! This module is the one owner of the layout and of the rules that depend on it: what a success is
//! ([`ReportWord::is_success`]), which statuses carry report bits ([`ReportWord::has_report_bits`]), which
//! source rows are SDR and that "no colour information" reads as sRGB ([`SourceColour::is_sdr`],
//! [`SourceColour::row`]). The spellings (`display-p3`, `bt2408` and so on) belong to `opencdr-policy`.
//!
//! The report moves to `opencdr-colour` when that crate lands (ADR-0002 decision 3, design §4.9); its
//! layout and codes move with it unchanged.
//!
//! [`ReportWord::decode`] is the one decoder of this word, used by the host; [`ReportWord::encode`] is the one
//! encoder, used by the guests. Neither reads anything but its argument.

/// The base byte of a success with no background applied.
pub const BASE_DONE: u32 = 0;
/// The base byte of a success with the background applied (status 9).
pub const BASE_DONE_BACKGROUND: u32 = 9;
/// The bit where the `source` field starts.
pub const SOURCE_SHIFT: u32 = 8;
/// The bit where the `mapping` field starts.
pub const MAPPING_SHIFT: u32 = 16;
/// The bit where the `gamut` field starts.
pub const GAMUT_SHIFT: u32 = 20;
/// The `fitted` bit.
pub const FITTED_BIT: u32 = 1 << 24;
/// The bit where the `dropped` field starts.
pub const DROPPED_SHIFT: u32 = 25;
/// The width of the `dropped` field, in bits.
pub const DROPPED_MASK: u32 = 0xF;
/// The most metadata fields a decoder can drop: one per field of the closed table (`META_FIELD_COUNT`). The value `15`
/// is unassigned.
pub const MAX_DROPPED: u8 = 14;
/// Bits 29 to 31: they must be zero, and so must the sign bit.
pub const RESERVED_BITS: u32 = 0xE000_0000;
/// Bits 8 to 31: the bits a non-success status must leave clear.
pub const REPORT_BITS: u32 = 0xFFFF_FF00;

/// The source colour a report names: the decoder's own enumeration, not the IR's colour-space codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceColour {
    /// No colour information: read as sRGB, and reported as assumed.
    None,
    /// sRGB.
    Srgb,
    /// Display P3.
    DisplayP3,
    /// Adobe RGB (1998).
    AdobeRgb,
    /// Rec.2020 (SDR, gamma 2.4 curve).
    Rec2020,
    /// Rec.2100 PQ (HDR).
    Rec2100Pq,
    /// Rec.2100 HLG (HDR).
    Rec2100Hlg,
    /// The pages of the input differ, so no single source row describes it (`255`).
    PagesDiffer,
}

impl SourceColour {
    /// The field value of this source.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Srgb => 1,
            Self::DisplayP3 => 2,
            Self::AdobeRgb => 3,
            Self::Rec2020 => 4,
            Self::Rec2100Pq => 5,
            Self::Rec2100Hlg => 6,
            Self::PagesDiffer => 255,
        }
    }

    /// The source named by a field value, or `None` when the value is unassigned.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::None,
            1 => Self::Srgb,
            2 => Self::DisplayP3,
            3 => Self::AdobeRgb,
            4 => Self::Rec2020,
            5 => Self::Rec2100Pq,
            6 => Self::Rec2100Hlg,
            255 => Self::PagesDiffer,
            _ => return None,
        })
    }

    /// The colour row this source is converted from: no colour information is read as sRGB. `PagesDiffer`
    /// names no row and is returned unchanged.
    #[must_use]
    pub const fn row(self) -> Self {
        match self {
            Self::None => Self::Srgb,
            other => other,
        }
    }

    /// Whether this source is an SDR row: sRGB, Display P3, Adobe RGB or Rec.2020, and no colour information
    /// (read as sRGB). HDR rows and the mixed pages are not SDR.
    #[must_use]
    pub const fn is_sdr(self) -> bool {
        matches!(
            self,
            Self::None | Self::Srgb | Self::DisplayP3 | Self::AdobeRgb | Self::Rec2020
        )
    }
}

/// The tone mapping a report says was applied (`0` means none).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mapping {
    /// No tone mapping.
    None,
    /// The BT.2408 Annex 5 EETF.
    Bt2408,
    /// Extended Reinhard.
    Reinhard,
    /// Luminance above 100 nits flattened.
    Clip,
}

impl Mapping {
    /// The field value of this mapping.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Bt2408 => 1,
            Self::Reinhard => 2,
            Self::Clip => 3,
        }
    }

    /// The mapping named by a field value, or `None` when the value is unassigned.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::None,
            1 => Self::Bt2408,
            2 => Self::Reinhard,
            3 => Self::Clip,
            _ => return None,
        })
    }
}

/// The gamut mapping a report says was applied (`0` means none).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gamut {
    /// No gamut mapping ran, or it changed no sample.
    None,
    /// The `desaturate` rule changed at least one sample.
    Desaturate,
}

impl Gamut {
    /// The field value of this gamut mapping.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Desaturate => 1,
        }
    }

    /// The gamut mapping named by a field value, or `None` when the value is unassigned.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::None,
            1 => Self::Desaturate,
            _ => return None,
        })
    }
}

/// A decoded colour report: the fields of a success word, each a typed value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    /// Whether the decoder composited alpha onto the background (base `9`).
    pub background_applied: bool,
    /// The source colour the decoder read.
    pub source: SourceColour,
    /// The tone mapping the decoder applied.
    pub mapping: Mapping,
    /// The gamut mapping the decoder applied.
    pub gamut: Gamut,
    /// Whether a page was fitted to its box.
    pub fitted: bool,
    /// The metadata fields the decoder read from the input and did not emit, because their values failed the IR
    /// predicate (`0` to [`MAX_DROPPED`]). The host checks it against the verified metadata count.
    pub dropped: u8,
}

impl Report {
    /// A plain success: no colour information, nothing converted, nothing fitted, nothing dropped. This is what a
    /// status of `0` means.
    pub const PLAIN: Self = Self {
        background_applied: false,
        source: SourceColour::None,
        mapping: Mapping::None,
        gamut: Gamut::None,
        fitted: false,
        dropped: 0,
    };
}

/// Why a status is not a valid success word. Every variant is an `internal-error` on the host: a decoder that
/// returns one has broken the guest contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportError {
    /// The base byte is neither `0` nor `9`.
    Base,
    /// A field holds a value the report does not assign (a `dropped` of `15`, for one).
    Unassigned,
    /// A reserved bit is set, the sign bit included.
    ReservedBits,
}

/// The one decoder and the one encoder of the colour report word, and the one owner of its shape rules.
pub struct ReportWord;

impl ReportWord {
    /// Whether `status` is a success: its base byte is `0` or `9`. Anything else is a refusal, or a fault when
    /// it also has report bits ([`ReportWord::has_report_bits`]).
    #[must_use]
    pub const fn is_success(status: i32) -> bool {
        matches!(
            status.cast_unsigned() & 0xFF,
            BASE_DONE | BASE_DONE_BACKGROUND
        )
    }

    /// Whether `status` has any of bits 8 to 31 set, the sign bit included. A non-success status with report
    /// bits is `internal-error`.
    #[must_use]
    pub const fn has_report_bits(status: i32) -> bool {
        status.cast_unsigned() & REPORT_BITS != 0
    }

    /// Decodes a success status word into its report.
    ///
    /// # Errors
    ///
    /// [`ReportError::ReservedBits`] when a bit of 29 to 31 is set, the sign bit included;
    /// [`ReportError::Base`] when the base byte is neither `0` nor `9`; [`ReportError::Unassigned`] when a field
    /// holds an unassigned value (a `dropped` of `15` included).
    pub fn decode(status: i32) -> Result<Report, ReportError> {
        let word = status.cast_unsigned();
        if word & RESERVED_BITS != 0 {
            return Err(ReportError::ReservedBits);
        }
        if !Self::is_success(status) {
            return Err(ReportError::Base);
        }
        let Some(source) = SourceColour::from_code((word >> SOURCE_SHIFT) & 0xFF) else {
            return Err(ReportError::Unassigned);
        };
        let Some(mapping) = Mapping::from_code((word >> MAPPING_SHIFT) & 0xF) else {
            return Err(ReportError::Unassigned);
        };
        let Some(gamut) = Gamut::from_code((word >> GAMUT_SHIFT) & 0xF) else {
            return Err(ReportError::Unassigned);
        };
        let dropped = u8::try_from((word >> DROPPED_SHIFT) & DROPPED_MASK)
            .ok()
            .filter(|dropped| *dropped <= MAX_DROPPED)
            .ok_or(ReportError::Unassigned)?;
        Ok(Report {
            background_applied: word & 0xFF == BASE_DONE_BACKGROUND,
            source,
            mapping,
            gamut,
            fitted: word & FITTED_BIT != 0,
            dropped,
        })
    }

    /// Encodes a report as the success status word a guest returns. `dropped` must be at most [`MAX_DROPPED`]: an
    /// honest decoder counts each field at most once, so it can never reach `15`.
    #[must_use]
    pub fn encode(report: Report) -> i32 {
        debug_assert!(
            report.dropped <= MAX_DROPPED,
            "a dropped count above MAX_DROPPED"
        );
        let base = if report.background_applied {
            BASE_DONE_BACKGROUND
        } else {
            BASE_DONE
        };
        let mut word = base;
        word |= report.source.code() << SOURCE_SHIFT;
        word |= report.mapping.code() << MAPPING_SHIFT;
        word |= report.gamut.code() << GAMUT_SHIFT;
        if report.fitted {
            word |= FITTED_BIT;
        }
        word |= (u32::from(report.dropped) & DROPPED_MASK) << DROPPED_SHIFT;
        word.cast_signed()
    }
}
