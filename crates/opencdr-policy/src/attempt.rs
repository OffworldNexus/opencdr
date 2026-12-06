//! The one constructor of an attempt's verifier parameters and decoder and encoder options (design
//! §4.2, ADR-0001 decision 11, ADR-0002 decision 8). The host core takes only an [`AttemptParams`],
//! and the only way to build one is [`Policy::attempt_params`]: its fields are private, so no caller
//! can pair a kind with flags the policy did not derive.
//!
//! Every flag is derived here from a valid policy. The animation and pages bits come from the kind
//! (through [`Permits`], the derivation the status table uses), the alpha-optional bit from
//! `channels = auto`, the layout from the channels and the depth, the metadata mode and the field mask
//! (the union of the metadata groups) from the policy,
//! and the colour space and the box from the policy. The output check is the capability table's
//! [`output_refusal`], and the colour-depth rule is the IR's own [`opencdr_ir`] check, mapped to a
//! rejection once, here.

use opencdr_ir::{
    DecoderOptions, EncoderOptions, IrError, MetaMode, VerifierFlags, VerifierParams,
};

use opencdr_core::report::Mapping;

use crate::code::Code;
use crate::colour_report::{ColourReport, ReportRule};
use crate::formats::Format;
use crate::key;
use crate::output::output_refusal;
use crate::policy::Policy;
use crate::rejected::Rejected;
use crate::status::Permits;
use crate::value::{Background, Channels, MetadataMode, Oversize, ToneMapping};

/// The verifier parameters and the decoder and encoder options of one attempt, built together by
/// [`Policy::attempt_params`]. The fields are private: an `AttemptParams` exists only as the output
/// of that constructor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttemptParams {
    verifier: VerifierParams,
    decoder: DecoderOptions,
    encoder: EncoderOptions,
    report: ReportRule,
}

impl AttemptParams {
    /// Checks a decoder's success status word against this attempt's colour and metadata rules (ADR-0002 decision 3,
    /// ADR-0001 decision 3). `meta_count` is the verified metadata count of the first header.
    ///
    /// # Errors
    ///
    /// `internal-error` for a word that is not a valid report, `invalid-ir` for a report that contradicts the
    /// policy. Call it after the verifier has accepted the stream's `End`.
    pub fn check_report(
        &self,
        status: i32,
        meta_count: u32,
    ) -> Result<ColourReport, Box<Rejected>> {
        self.report.check(status, meta_count)
    }

    /// The verifier's parameters: the window the verifier reads before each frame.
    #[must_use]
    pub const fn verifier(&self) -> VerifierParams {
        self.verifier
    }

    /// The decoder's options, as typed.
    #[must_use]
    pub const fn decoder(&self) -> DecoderOptions {
        self.decoder
    }

    /// The encoder's options, as typed.
    #[must_use]
    pub const fn encoder(&self) -> EncoderOptions {
        self.encoder
    }

    /// The box the attempt's pages are fitted to: the caps a decoder's `dimensions-exceeded` and `pixels-exceeded`
    /// statuses name as their limit.
    #[must_use]
    pub const fn page_caps(&self) -> opencdr_core::PageCaps {
        opencdr_core::PageCaps {
            max_width: self.verifier.max_width(),
            max_height: self.verifier.max_height(),
            max_pixels: self.verifier.max_pixels(),
        }
    }
}

impl Policy {
    /// The verifier parameters and the decoder and encoder options of an attempt with this policy.
    ///
    /// # Errors
    ///
    /// The policy-only `output-not-available` of the capability table: a kind, depth, channel set or
    /// output the target cannot hold, such as `kind = pages` with WebP. Also `output-not-available`
    /// with `key: color_space` when the colour space needs more bits than the depth. No error
    /// carries input bytes, and the decoder never runs for either.
    pub fn attempt_params(&self) -> Result<AttemptParams, Box<Rejected>> {
        if let Some(refusal) = output_refusal(self) {
            return Err(Box::new(refusal));
        }
        let depth = self.bit_depth();
        // `auto` resolves per document to the RGB base; the alpha twin is what its flag admits.
        let layout = self
            .channels()
            .layout(depth)
            .or(Channels::Rgb.layout(depth))
            .ok_or_else(internal_rejection)?;
        let permits = Permits::for_kind(self.kind());
        let flags = VerifierFlags::new(
            permits.animation,
            meta_mode(self.metadata()),
            permits.pages,
            self.channels() == Channels::Auto,
            layout,
        )
        .map_err(refusal_of)?;
        let caps = self.page_caps();
        let verifier = VerifierParams::new(
            caps.max_width,
            caps.max_height,
            self.color_space(),
            flags,
            caps.max_pixels,
            self.meta_fields(),
        )
        .map_err(refusal_of)?;
        let (background_reject, background_rgb) = background_parts(self.background());
        let decoder = DecoderOptions::from_params(
            &verifier,
            self.oversize() == Oversize::Reject,
            background_reject,
            background_rgb,
        )
        .map_err(refusal_of)?;
        // PNG and TIFF are lossless by construction; WebP is lossless only when asked.
        let encoder = EncoderOptions::new(
            self.lossless() || self.output_format() != Format::Webp,
            self.metadata() == MetadataMode::Keep,
        );
        let report = ReportRule::new(
            self.color_space(),
            mapping_of(self.tone_mapping()),
            self.oversize() == Oversize::Reject,
            u32::try_from(self.meta_fields().iter().count()).unwrap_or(u32::MAX),
        );
        Ok(AttemptParams {
            verifier,
            decoder,
            encoder,
            report,
        })
    }
}

/// The report's tone-mapping code of the policy's mapping. Only `none` exists until the colour epic enables the
/// mappings; each new variant adds its row here.
const fn mapping_of(mapping: ToneMapping) -> Mapping {
    match mapping {
        ToneMapping::None => Mapping::None,
    }
}

/// The IR's metadata mode of the policy's spelling. This is the one mapping between the two.
const fn meta_mode(mode: MetadataMode) -> MetaMode {
    match mode {
        MetadataMode::None => MetaMode::None,
        MetadataMode::Keep => MetaMode::Keep,
        MetadataMode::External => MetaMode::External,
    }
}

/// The options' background bits: a reject flag and the colour, which is zero when rejecting.
const fn background_parts(background: Background) -> (bool, u32) {
    match background {
        Background::Colour(rgb) => (false, rgb),
        Background::Reject => (true, 0),
    }
}

/// Maps a refusal of an IR constructor. A colour space too deep for the depth is the output's limit,
/// named by its key. Every other refusal is a broken invariant of a policy that has been checked, so
/// it is an internal error, never a rejection of the input.
fn refusal_of(error: IrError) -> Box<Rejected> {
    match error {
        IrError::ColourTooShallow => {
            Box::new(Rejected::new(Code::OutputNotAvailable).with_key(key::COLOR_SPACE))
        }
        // `MetaModeMaskMismatch` and `ReservedMetaFieldBits` cannot reach here: the policy builder makes them unreachable.
        _ => internal_rejection(),
    }
}

/// The `internal-error` rejection of a broken invariant.
fn internal_rejection() -> Box<Rejected> {
    Box::new(Rejected::new(Code::InternalError))
}
