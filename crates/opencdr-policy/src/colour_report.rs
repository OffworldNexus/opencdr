//! The colour report of a successful decoder, checked against the attempt's policy (ADR-0002 decision 3, design
//! §4.2, COL-6). The decoder says what it did to the colours in one word; `opencdr-core` owns that word, its
//! layout and the rules that depend on the layout (`SourceColour::is_sdr`, `SourceColour::row`). This module
//! decodes the word, checks it against what the attempt asked for, and gives the typed fields the host puts in
//! `Disarmed`. The spellings of the names (`display-p3`, `bt2408`, `desaturate`) are the policy's, and they live
//! here, once, behind [`ReportName`].
//!
//! A word the report does not assign is `internal-error`. A report that contradicts the policy is `invalid-ir`:
//! the mapping is neither none nor the policy's; a mapping with an SDR source, or none with an HDR source and an
//! SDR target; gamut mapping when the source row is the target row; a fitted page under `oversize = reject`; and a
//! metadata count (`dropped` plus the verified first header's `meta_count`) above the number of fields the mask
//! permits, which under `metadata = "none"` means any drop at all (ADR-0001 decision 3).
//! Under mixed pages (`255`) only the mapping rule and the fit rule apply, since no single source row describes
//! the input. The report is honest-decoder behaviour: these checks catch a contradiction, never a lie.

use opencdr_core::report::{Gamut, Mapping, Report, ReportWord, SourceColour};
use opencdr_ir::ColorSpace;

use crate::code::Code;
use crate::rejected::Rejected;

/// The policy's spelling of a report value. A value with no spelling (no colour information's row, no mapping,
/// no gamut mapping) names nothing and is `None`.
pub trait ReportName {
    /// The policy and wire name of this value, if it has one.
    fn name(&self) -> Option<&'static str>;
}

impl ReportName for SourceColour {
    fn name(&self) -> Option<&'static str> {
        Some(match self {
            Self::Srgb | Self::None => "srgb",
            Self::DisplayP3 => "display-p3",
            Self::AdobeRgb => "adobe-rgb",
            Self::Rec2020 => "rec2020",
            Self::Rec2100Pq => "rec2100-pq",
            Self::Rec2100Hlg => "rec2100-hlg",
            Self::PagesDiffer => return None,
        })
    }
}

impl ReportName for Mapping {
    fn name(&self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Bt2408 => Some("bt2408"),
            Self::Reinhard => Some("reinhard"),
            Self::Clip => Some("clip"),
        }
    }
}

impl ReportName for Gamut {
    fn name(&self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Desaturate => Some("desaturate"),
        }
    }
}

/// The checked colour report of one successful attempt: the decoder's own account, checked for coherence with the
/// policy. The output's own colour space is checked separately, from the verified headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColourReport {
    /// Whether the decoder composited alpha onto the background (status 9).
    pub background_applied: bool,
    /// Whether the decoder fitted a page to its box.
    pub fitted: bool,
    /// The source row the decoder read: `Srgb` when there was no colour information, `None` when the pages differ.
    pub source_color_space: Option<SourceColour>,
    /// Whether the input had no colour information and was read as sRGB.
    pub source_color_assumed: bool,
    /// The tone mapping that ran, if any. Always absent in 0.1.x, where the policy's mapping is `none` (owner decision #258).
    pub tone_mapping_applied: Option<Mapping>,
    /// The gamut mapping that changed a sample, if any.
    pub gamut_mapping_applied: Option<Gamut>,
    /// The metadata fields the decoder read and did not emit (its own count, unverified beyond the coherence rule).
    pub metadata_dropped: u8,
}

impl ColourReport {
    fn of(report: Report) -> Self {
        Self {
            background_applied: report.background_applied,
            fitted: report.fitted,
            source_color_space: (report.source != SourceColour::PagesDiffer)
                .then(|| report.source.row()),
            source_color_assumed: report.source == SourceColour::None,
            tone_mapping_applied: (report.mapping != Mapping::None).then_some(report.mapping),
            gamut_mapping_applied: (report.gamut != Gamut::None).then_some(report.gamut),
            metadata_dropped: report.dropped,
        }
    }
}

/// What an attempt's report must agree with: its target colour space, the tone mapping its policy asks for, whether
/// its policy refuses a fitted page, and how many metadata fields its mask permits. Built once by the policy, with the
/// attempt's parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportRule {
    target: ColorSpace,
    mapping: Mapping,
    oversize_reject: bool,
    mask_fields: u32,
}

impl ReportRule {
    /// The rule of an attempt with this target, tone mapping and oversize mode, and whose metadata mask permits
    /// `mask_fields` fields (zero under `metadata = "none"`).
    #[must_use]
    pub const fn new(
        target: ColorSpace,
        mapping: Mapping,
        oversize_reject: bool,
        mask_fields: u32,
    ) -> Self {
        Self {
            target,
            mapping,
            oversize_reject,
            mask_fields,
        }
    }

    /// Checks a success status word against the rule and returns the report's fields. `meta_count` is the verified
    /// metadata count of the document's first header: the fields the stream carries.
    ///
    /// # Errors
    ///
    /// `internal-error` when the word is not a valid report, and `invalid-ir` when the report contradicts the
    /// rule. Neither carries the word's bytes or any input byte.
    pub fn check(&self, status: i32, meta_count: u32) -> Result<ColourReport, Box<Rejected>> {
        let report =
            ReportWord::decode(status).map_err(|_| Box::new(Rejected::new(Code::InternalError)))?;
        if self.contradicts(&report, meta_count) {
            return Err(Box::new(Rejected::new(Code::InvalidIr)));
        }
        Ok(ColourReport::of(report))
    }

    /// Whether `report` contradicts this rule. The mapping, fit and metadata rules always apply; under mixed pages
    /// the colour-row rules do not.
    fn contradicts(&self, report: &Report, meta_count: u32) -> bool {
        if report.mapping != Mapping::None && report.mapping != self.mapping {
            return true;
        }
        if report.fitted && self.oversize_reject {
            return true;
        }
        // The dropped fields and the carried fields are disjoint and both lie in the mask: a count above the mask is a
        // lie. Under `metadata = "none"` the mask is empty, so any drop is a lie.
        // An overflow of the sum is a lie too (it cannot happen with `u8` and `u32` inputs, but the check never assumes so).
        let claimed = u64::from(report.dropped).checked_add(u64::from(meta_count));
        if claimed.is_none_or(|sum| sum > u64::from(self.mask_fields)) {
            return true;
        }
        if report.source == SourceColour::PagesDiffer {
            return false;
        }
        let mapping_on_sdr = report.mapping != Mapping::None && report.source.is_sdr();
        let no_mapping_on_hdr = report.mapping == Mapping::None
            && !report.source.is_sdr()
            && target_row(self.target).is_sdr();
        let gamut_on_same_row =
            report.gamut != Gamut::None && report.source.row() == target_row(self.target);
        mapping_on_sdr || no_mapping_on_hdr || gamut_on_same_row
    }
}

/// The report row of a target colour space. The target is the policy's; its rows are the report's rows.
const fn target_row(target: ColorSpace) -> SourceColour {
    match target {
        ColorSpace::Srgb => SourceColour::Srgb,
        ColorSpace::DisplayP3 => SourceColour::DisplayP3,
    }
}
