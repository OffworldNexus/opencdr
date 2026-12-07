//! The status-to-code table (ADR-0001 decisions 8 and 11, design §4.2): one table, shared by every
//! host, that turns a guest's status into a typed outcome, and the skip rule that lets an earlier
//! attempt's refusal fact discard a later alternative of another kind. The status numbers are the
//! constants of `opencdr-core`, so this table never restates them.

use opencdr_core::report::ReportWord;
use opencdr_core::status::{decoder, encoder};

use opencdr_core::PageCaps;

use crate::code::Code;
use crate::formats::Format;
use crate::key;
use crate::kind::Kind;
use crate::limit::LimitValue;
use crate::rejected::Rejected;

impl Source {
    /// The source a decoder of `format` reports under: the TIFF decoder is the only one that may return
    /// status 11 (camera RAW), so the table needs to know which decoder ran.
    #[must_use]
    pub const fn of(format: Format) -> Self {
        match format {
            Format::Tiff => Self::Tiff,
            Format::Png | Format::Jpeg | Format::Gif | Format::Webp | Format::Bmp => Self::Other,
        }
    }
}

/// The refusal flags an attempt's decoder was started with: whether it permits animation (`bit 0`)
/// and pages (`bit 3`), both derived from the alternative's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Permits {
    /// Animated input is permitted: the alternative's kind is `animation`.
    pub animation: bool,
    /// Multi-page input is permitted: the alternative's kind is `pages`.
    pub pages: bool,
}

impl Permits {
    /// The permissions an alternative of `kind` derives.
    #[must_use]
    pub const fn for_kind(kind: Kind) -> Self {
        Self {
            animation: matches!(kind, Kind::Animation),
            pages: matches!(kind, Kind::Pages),
        }
    }

    /// The kind these permissions came from. Neither flag set is an image.
    #[must_use]
    pub const fn kind(self) -> Kind {
        if self.pages {
            Kind::Pages
        } else if self.animation {
            Kind::Animation
        } else {
            Kind::Image
        }
    }
}

/// Which decoder returned a status. Only the TIFF decoder may return status 11.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The TIFF decoder, whose pre-scan can name camera RAW.
    Tiff,
    /// Any other decoder.
    Other,
}

/// The typed outcome of a decoder's return value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeOutcome {
    /// The decoder finished with a success word (low byte `0` or `9`). Its colour report is checked against
    /// the attempt after the verifier's `End`, by `AttemptParams::check_report`.
    Success(i32),
    /// The decoder refused, or the status is a fault.
    Refused(Rejected),
}

/// The typed outcome of a decoder status (ADR-0001 decisions 3 and 8, the table in design §4.2). A success is a
/// low byte of `0` or `9`, with the colour report word in bits 8 to 23 (checked later). Otherwise: `1` malformed;
/// `2` unsupported input; `3` and `4` dimensions and pixels over the cap; `5` animated and `7` multi-page, each
/// `invalid-ir` when the attempt's flag already permits that shape, else refused with `key: kind`; `6` internal;
/// `8` alpha refused; `10` tone mapping needed (`invalid-ir` in 0.1.x, #258); `11` camera RAW, from the TIFF decoder only; `12` unsupported
/// colour description. A non-success status with any bit of 8 to 31 set, a negative one included, is
/// `internal-error`, as is anything else.
#[must_use]
pub fn decoder_outcome(
    status: i32,
    source: Source,
    permits: Permits,
    caps: PageCaps,
) -> DecodeOutcome {
    if ReportWord::is_success(status) {
        return DecodeOutcome::Success(status);
    }
    if ReportWord::has_report_bits(status) {
        return refused(Rejected::new(Code::InternalError));
    }
    match status {
        decoder::MALFORMED_INPUT => refused(Rejected::new(Code::MalformedInput)),
        decoder::UNSUPPORTED_INPUT => refused(Rejected::new(Code::UnsupportedInput)),
        // Before any IR, so no page size is known: the limit (the box, or the pixel cap) is what the refusal names.
        decoder::DIMENSIONS_EXCEEDED => refused(
            Rejected::new(Code::DimensionsExceeded)
                .with_key(key::MAX_DIMENSIONS)
                .with_limit(LimitValue::Dimensions {
                    width: caps.max_width,
                    height: caps.max_height,
                }),
        ),
        decoder::PIXELS_EXCEEDED => refused(
            Rejected::new(Code::PixelsExceeded)
                .with_key(key::MAX_PIXELS)
                .with_limit(LimitValue::Pixels(caps.max_pixels)),
        ),
        decoder::ANIMATED_INPUT if permits.animation => refused(Rejected::new(Code::InvalidIr)),
        decoder::ANIMATED_INPUT => refused(
            Rejected::new(Code::AnimationNotAllowed)
                .with_key(key::KIND)
                .with_kind(permits.kind()),
        ),
        decoder::MULTI_PAGE_INPUT if permits.pages => refused(Rejected::new(Code::InvalidIr)),
        decoder::MULTI_PAGE_INPUT => refused(
            Rejected::new(Code::PagesNotAllowed)
                .with_key(key::KIND)
                .with_kind(permits.kind()),
        ),
        decoder::ALPHA_REFUSED => {
            refused(Rejected::new(Code::AlphaNotAllowed).with_key(key::BACKGROUND))
        }
        // In 0.1.x no honest decoder returns `10`: an HDR source is refused as `12` in the pre-scan, so this is a
        // broken guest contract, not a rejection that could name reserved values (ADR-0002 decision 3, #258).
        decoder::HDR_NEEDS_TONE_MAPPING => refused(Rejected::new(Code::InvalidIr)),
        decoder::CAMERA_RAW_REFUSED if source == Source::Tiff => {
            refused(Rejected::new(Code::UnsupportedFormat).with_input_format("raw"))
        }
        decoder::UNSUPPORTED_COLOR => refused(Rejected::new(Code::UnsupportedColor)),
        _ => refused(Rejected::new(Code::InternalError)),
    }
}

fn refused(rejected: Rejected) -> DecodeOutcome {
    DecodeOutcome::Refused(rejected)
}

/// The typed outcome of an encoder's return value: `0` done; `1` output not available; `2` the output passed its
/// byte ceiling, which is `output-bytes-exceeded` (key `max_output_bytes`, the `applied_limit` as the limit) for
/// TIFF and an internal error for any other format; anything else (including `6`) is `internal-error`.
///
/// `applied_limit` is the ceiling the attempt ran under: the policy's `max_output_bytes`, or the classic TIFF
/// ceiling when that is lower (ADR-0002 decision 7).
///
/// # Errors
///
/// The rejection of the encoder's refusal.
pub fn encoder_outcome(
    status: i32,
    output: Format,
    applied_limit: u64,
) -> Result<(), Box<Rejected>> {
    match status {
        encoder::DONE => Ok(()),
        encoder::OUTPUT_NOT_AVAILABLE => Err(Box::new(
            Rejected::new(Code::OutputNotAvailable).with_key(key::OUTPUT_FORMAT),
        )),
        encoder::OUTPUT_BYTES_EXCEEDED if output == Format::Tiff => {
            Err(Box::new(Rejected::exceeded(
                Code::OutputBytesExceeded,
                key::MAX_OUTPUT_BYTES,
                LimitValue::Bytes(applied_limit),
            )))
        }
        _ => Err(Box::new(Rejected::new(Code::InternalError))),
    }
}

/// A fact an earlier attempt's refusal established about the input's shape, which can skip a later
/// alternative whose kind would refuse the same input (ADR-0001 decision 11 (c)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarlierFact {
    /// The input has several pages (status 7 without the pages permission).
    MultiPage,
    /// The input is animated (status 5 without the animation permission).
    Animated,
    /// The input is camera RAW, which no alternative can read (status 11).
    CameraRaw,
    /// The input's colour description is one OpenCDR does not convert: fixed by the file, so no alternative
    /// can read it (status 12).
    UnsupportedColor,
}

/// The fact a decoder status establishes, if it is a skip source. Only a refusal the attempt's own
/// flags exclude is a skip source: a status 5 or 7 with that permission set is `invalid-ir`, and
/// any other status is not a fact at all.
#[must_use]
pub fn fact_of(status: i32, source: Source, permits: Permits) -> Option<EarlierFact> {
    match status {
        decoder::ANIMATED_INPUT if !permits.animation => Some(EarlierFact::Animated),
        decoder::MULTI_PAGE_INPUT if !permits.pages => Some(EarlierFact::MultiPage),
        decoder::CAMERA_RAW_REFUSED if source == Source::Tiff => Some(EarlierFact::CameraRaw),
        decoder::UNSUPPORTED_COLOR => Some(EarlierFact::UnsupportedColor),
        _ => None,
    }
}

/// The refusal a later alternative of `kind` takes from an earlier fact, or `None` when the
/// alternative still runs. Camera RAW skips every alternative, whatever its kind.
#[must_use]
pub fn skip_refusal(fact: EarlierFact, kind: Kind) -> Option<Rejected> {
    match fact {
        EarlierFact::MultiPage => (kind != Kind::Pages).then(|| {
            Rejected::new(Code::PagesNotAllowed)
                .with_key(key::KIND)
                .with_kind(kind)
        }),
        EarlierFact::Animated => (kind != Kind::Animation).then(|| {
            Rejected::new(Code::AnimationNotAllowed)
                .with_key(key::KIND)
                .with_kind(kind)
        }),
        EarlierFact::CameraRaw => {
            Some(Rejected::new(Code::UnsupportedFormat).with_input_format("raw"))
        }
        EarlierFact::UnsupportedColor => Some(Rejected::new(Code::UnsupportedColor)),
    }
}
